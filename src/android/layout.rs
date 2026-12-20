//! Android input and density-independent phone layout.
#[derive(Default)]
pub struct Layout {
    pub portrait: bool,
    landscape_zoom: Option<f32>,
    deferred: Vec<egui::Event>,
    origin: Option<egui::Pos2>,
    contact: Option<(egui::TouchId, egui::Pos2)>,
}

impl Layout {
    pub fn saved_zoom(&self, current: f32) -> f32 {
        self.landscape_zoom.unwrap_or(current)
    }

    pub fn adapt_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        ctx.options_mut(|options| options.input_options.max_click_dist = 9.0);
        // A canceled Android touch emits PointerGone without a button-up.
        // egui deliberately keeps such drags alive for desktop windows.
        // Invalidate the tap and release before the next gesture arrives.
        use egui::{Event, TouchPhase};
        if !raw.events.is_empty() {
            for event in std::mem::take(&mut raw.events) {
                if let Event::Touch { device_id, id, phase, pos, force } = event {
                    match phase {
                        TouchPhase::Start if self.contact.is_none() => self.contact = Some((id, pos)),
                        _ if self.contact.map(|c| c.0) != Some(id) => (),
                        TouchPhase::Move => self.contact = Some((id, pos)),
                        TouchPhase::End => {
                            // Fast swipes can arrive with only DOWN and UP. Winit's
                            // release still uses the last move's coordinates.
                            if self.contact.take().is_some_and(|(_, p)| p.distance(pos) > 9.0) {
                                raw.events.push(Event::Touch { device_id, id, phase: TouchPhase::Move, pos, force });
                                raw.events.push(Event::PointerMoved(pos));
                            }
                        }
                        TouchPhase::Cancel => {
                            self.contact = None;
                            self.deferred.clear();
                            ctx.stop_dragging();
                            let start = self.origin.unwrap_or(pos);
                            raw.events.push(Event::PointerMoved(start + egui::vec2(0., 12.)));
                            raw.events.push(Event::PointerButton {
                                pos, button: egui::PointerButton::Primary, pressed: false,
                                modifiers: egui::Modifiers::NONE,
                            });
                        }
                        _ => (),
                    }
                }
                raw.events.push(event);
            }
        }
        // Android can deliver the whole gesture between two rendered frames.
        // Hit-test at the original press. A scroll needs a frame with motion
        // while the pointer is still down, even for a single batched flick.
        // Keep small finger movements in the same frame as the tap.
        if !self.deferred.is_empty() {
            self.deferred.append(&mut raw.events);
            std::mem::swap(&mut raw.events, &mut self.deferred);
        }
        let mut pressed = false;
        let mut moved = false;
        let mut split = None;
        for (i, event) in raw.events.iter().enumerate() {
            if let Event::Touch { phase, pos, .. } = event {
                match phase {
                    TouchPhase::Start => {
                        self.origin = Some(*pos);
                        pressed = true;
                    }
                    TouchPhase::Move => {
                        if self.origin.is_some_and(|p| p.distance(*pos) > 9.0) {
                            if pressed {
                                split = Some(i);
                                break;
                            }
                            moved = true;
                        }
                    }
                    TouchPhase::End => {
                        if pressed || moved {
                            split = Some(i);
                            break;
                        }
                        self.origin = None;
                    }
                    TouchPhase::Cancel => self.origin = None,
                }
            }
        }
        if let Some(index) = split {
            self.deferred = raw.events.split_off(index);
            ctx.request_repaint();
        }

        let Some(rect) = raw.screen_rect else { return };
        let zoom = ctx.zoom_factor();
        let size = rect.size() * zoom;
        if size.min_elem() < 80.0 || !size.is_finite() {
            return;
        }
        // The IME and split screen can make a narrow phone wider than it is tall.
        let portrait = size.y > size.x || size.x < 540.0;
        let mut preferred = zoom;
        if portrait != self.portrait {
            self.portrait = portrait;
            if portrait {
                self.landscape_zoom = Some(zoom);
                preferred = 1.0;
            } else {
                preferred = self.landscape_zoom.take().unwrap_or(1.0);
            }
        }
        // Work in density-independent points and keep the keyboard from shrinking the UI.
        let fit = if portrait {
            size.x / 360.0
        } else {
            (size.x / crate::MIN_SIZE[0]).min(size.y / crate::MIN_SIZE[1])
        };
        let target = preferred.min(fit);
        if (target - zoom).abs() > 0.001 {
            ctx.set_zoom_factor(target);
        }
    }
}

pub fn feedback(ctx: &egui::Context, id: egui::Id, active: bool) -> f32 {
    ctx.animate_bool_with_time(id.with("feedback"), active, 0.14)
}

pub fn mini_slot(card: egui::Rect, i: f32) -> egui::Rect {
    egui::Rect::from_center_size(
        egui::pos2(card.right() - 28.0 - i * 50.0, card.center().y),
        egui::vec2(50.0, 52.0),
    )
}

// Let the surrounding scroll area own vertical drags even when the finger
// lands on a slider. Lock the axis once per gesture, including reversals.
pub fn slider_touch(resp: &egui::Response) -> Option<egui::Pos2> {
    let ctx = &resp.ctx;
    let key = resp.id.with("slider-axis");
    let (pressed, down, origin, pos) = ctx.input(|i| (
        i.pointer.primary_pressed(), i.pointer.primary_down(),
        i.pointer.press_origin(), i.pointer.interact_pos(),
    ));
    if pressed || !down {
        ctx.data_mut(|d| d.remove::<bool>(key));
    }
    if resp.clicked() {
        return resp.interact_pointer_pos();
    }
    let origin = origin?;
    let pos = pos?;
    if !down || !resp.enabled() || !resp.interact_rect.contains(origin) {
        return None;
    }
    if pressed && resp.is_pointer_button_down_on() {
        ctx.data_mut(|d| d.insert_temp(key, false));
    }
    let delta = pos - origin;
    let horizontal = ctx.data(|d| d.get_temp::<bool>(key))?;
    if !horizontal {
        if delta.length() <= 9.0 { return None; }
        if delta.y.abs() >= delta.x.abs() {
            ctx.data_mut(|d| d.remove::<bool>(key));
            return None;
        }
        ctx.data_mut(|d| d.insert_temp(key, true));
    }
    Some(pos)
}

/// Only one gesture owner per strip. Forward vertical motion to the page
/// before entering the horizontal ScrollArea, including on a diagonal swipe.
pub fn filter_strip(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui)) -> f32 {
    use egui::{Rect, Sense, ScrollArea, vec2, scroll_area::{ScrollSource, DragScroll, ScrollBarVisibility}};
    let id = ui.scope_id().with("mobile-filters");
    let width = ui.available_width();
    let bounds = Rect::from_min_size(ui.cursor().min, vec2(width, 48.0));
    let drag = ui.interact(bounds, id, Sense::DRAG);
    let mut x = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or_default();
    let axis = id.with("horizontal");
    if drag.drag_started() {
        ui.data_mut(|d| d.remove::<bool>(axis));
    }
    if drag.dragged() {
        let v = if ui.data(|d| d.get_temp::<bool>(axis)).is_some() {
            drag.drag_delta()
        } else {
            let v = drag.total_drag_delta().unwrap_or_default();
            if v.length() > 9.0 {
                ui.data_mut(|d| d.insert_temp(axis, v.x.abs() > v.y.abs()));
                v
            } else { egui::Vec2::ZERO }
        };
        if ui.data(|d| d.get_temp::<bool>(axis)).unwrap_or_default() {
            x -= v.x;
        } else {
            ui.scroll_with_delta_animation(vec2(0., v.y), egui::style::ScrollAnimation::none());
        }
    }
    let out = ScrollArea::horizontal().id_salt(id).max_width(width)
        .scroll_source(ScrollSource { drag: DragScroll::Never, ..Default::default() })
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
        .horizontal_scroll_offset(x.max(0.))
        .show(ui, |ui| ui.horizontal(content));
    let offset = out.state.clamped_offset().x;
    ui.data_mut(|d| d.insert_temp(id, offset));
    offset
}

pub fn menu_width(screen: f32, requested: f32) -> f32 {
    requested.max(240.).min((screen - 48.).max(1.))
}
