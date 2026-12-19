//! Android input and density-independent phone layout.
#[derive(Default)]
pub struct Layout {
    pub portrait: bool,
    landscape_zoom: Option<f32>,
    deferred: Vec<egui::Event>,
    origin: Option<egui::Pos2>,
}

impl Layout {
    pub fn saved_zoom(&self, current: f32) -> f32 {
        self.landscape_zoom.unwrap_or(current)
    }

    pub fn adapt_input(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        ctx.options_mut(|options| options.input_options.max_click_dist = 9.0);
        // Android can deliver the whole gesture between two rendered frames.
        // Hit-test at the original press. A scroll needs a frame with motion
        // while the pointer is still down, even for a single batched flick.
        // Keep small finger movements in the same frame as the tap.
        if !self.deferred.is_empty() {
            self.deferred.append(&mut raw.events);
            std::mem::swap(&mut raw.events, &mut self.deferred);
        }
        use egui::{Event, TouchPhase};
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
        let portrait = size.y > size.x;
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
