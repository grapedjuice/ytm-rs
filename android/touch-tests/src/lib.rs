//! Headless egui regression tests. Exercise the app's Android input adapter
//! against a small playlist fixture without a device or a network account.
#![cfg(test)]
use egui::{
    Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, TouchPhase, pos2, vec2,
};
#[path = "../../../src/android/layout.rs"]
mod layout;
const MIN_SIZE: [f32; 2] = [760., 480.];
fn touch(phase: TouchPhase, y: f32) -> Vec<Event> {
    touch_at(phase, pos2(172., y))
}

fn touch_at(phase: TouchPhase, p: Pos2) -> Vec<Event> {
    let touch = Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos: p,
        force: None,
    };
    let press = |pressed| Event::PointerButton {
        pos: p,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    match phase {
        TouchPhase::Start => vec![touch, Event::PointerMoved(p), press(true)],
        TouchPhase::Move => vec![touch, Event::PointerMoved(p)],
        _ => vec![touch, press(false), Event::PointerGone],
    }
}

fn header(ui: &mut egui::Ui, w: f32) -> f32 {
    const NAME: &str =
        "Canciones favoritas para escuchar en casa y en la carretera durante el verano de 2026";
    ui.set_max_width(ui.available_width() - 24.);
    let available = ui.available_width();
    ui.allocate_ui_with_layout(
        vec2(available, 0.),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            let side = (available * 0.50).clamp(112., 204.);
            ui.allocate_exact_size(vec2(side, side), Sense::click());
            ui.add_space(12.);
            ui.vertical(|ui| {
                ui.set_width(available);
                let title = ui.add(egui::Label::new(egui::RichText::new(NAME).size(24.)).wrap());
                assert!(
                    title.rect.width() <= available + 1. && title.rect.height() > 34.,
                    "{:?} {}",
                    title.rect,
                    available
                );
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(available, 48.),
                        egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true),
                        |ui| {
                            for width in [138., 128., 149., 126., 48.] {
                                let rect =
                                    ui.allocate_exact_size(vec2(width, 48.), Sense::click()).0;
                                assert!(rect.right() <= w, "Button overflow {rect:?}");
                            }
                        },
                    );
                });
            });
        },
    );

    available
}

fn test(w: f32, batched: bool) {
    let ctx = Context::default();
    let mut layout = layout::Layout::default();
    let mut t = 0.;
    let mut count = 0;
    let mut frame = |events: Vec<Event>| {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 740.))),
            time: Some(t),
            events,
            ..Default::default()
        };
        t += 1. / 60.;
        layout.adapt_input(&ctx, &mut raw);
        let mut scroll = 0.;
        let mut output = ctx.run_ui(raw, |ui| {
            use egui::scroll_area::{DragScroll, ScrollSource};
            let out = egui::ScrollArea::vertical()
                .auto_shrink(false)
                .scroll_source(ScrollSource {
                    drag: DragScroll::Always,
                    ..Default::default()
                })
                .show(ui, |ui| {
                    let available = header(ui, w);
                    for _ in 0..50 {
                        let (r, _) = ui.allocate_exact_size(vec2(available, 74.), Sense::hover());
                        let res = ui.interact(
                            r.with_max_x(r.right() - 48.),
                            ui.next_auto_id().with("tap"),
                            Sense::click(),
                        );
                        if res.clicked() {
                            count += 1;
                        }
                    }
                });
            scroll = out.state.clamped_offset().y;
        });
        output.textures_delta.clear();
        (count, scroll)
    };
    for _ in 0..3 {
        frame(vec![]);
    }
    use TouchPhase::*;
    let batch = [touch(Start, 600.), touch(Move, 607.), touch(End, 607.)].concat();
    frame(batch);
    let tap = frame(vec![]);
    assert_eq!(tap.0, 1, "tap {w}: {tap:?}");
    for _ in 0..10 {
        frame([touch(Start, 600.), touch(End, 600.)].concat());
        frame(vec![]);
    }
    assert_eq!(frame(vec![]).0, 11);
    let swipe = if batched {
        frame(
            [
                touch(Start, 600.),
                touch(Move, 510.),
                touch(Move, 420.),
                touch(End, 420.),
            ]
            .concat(),
        );
        frame(vec![]);
        frame(vec![])
    } else {
        frame(touch(Start, 600.));
        for n in 1..11 {
            frame(touch(Move, 600. - 18. * n as f32));
        }
        frame(touch(End, 420.))
    };
    assert!(swipe.0 == 11 && swipe.1 > 100., "swipe {w}: {swipe:?}");
}

#[test]
fn one_tap_one_action_and_swipes_scroll() {
    for w in [360., 390., 412., 480.] {
        for batched in [true, false] {
            test(w, batched);
        }
    }
}

#[test]
fn rotation_preserves_zoom() {
    let ctx = Context::default();
    let mut layout = layout::Layout::default();
    for (width, height, portrait) in [(360., 740., true), (960., 540., false), (360., 740., true)] {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
            ..Default::default()
        };
        layout.adapt_input(&ctx, &mut raw);
        assert_eq!(layout.portrait, portrait);
        assert_eq!(layout.saved_zoom(ctx.zoom_factor()), 1.);
    }
}

#[test]
fn dragging_the_handle_preserves_the_release_position() {
    use egui::scroll_area::{DragScroll, ScrollSource};
    let ctx = Context::default();
    let mut layout = layout::Layout::default();
    let mut dragging = false;
    let mut drop_at = None;
    let mut time = 0.0;
    let mut frame = |mut events: Vec<Event>| {
        for event in &mut events {
            match event {
                Event::PointerMoved(p)
                | Event::Touch { pos: p, .. }
                | Event::PointerButton { pos: p, .. } => p.x = 22.,
                _ => {}
            }
        }
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(360., 740.))),
            time: Some(time),
            events,
            ..Default::default()
        };
        time += 1. / 60.;
        layout.adapt_input(&ctx, &mut raw);
        let mut output = ctx.run_ui(raw, |ui| {
            let out = egui::ScrollArea::vertical()
                .auto_shrink(false)
                .scroll_source(ScrollSource {
                    drag: DragScroll::Always,
                    ..Default::default()
                })
                .show(ui, |ui| {
                    for i in 0..30 {
                        let row = Rect::from_min_size(ui.cursor().min, vec2(44., 74.));
                        let grip = ui.interact(row, ui.scope_id().with(i), Sense::DRAG);
                        if grip.dragged_by(PointerButton::Primary)
                            && ui.input(|input| input.pointer.is_decidedly_dragging())
                        {
                            dragging = true;
                        }
                        let (r, _) = ui.allocate_exact_size(vec2(336., 74.), Sense::hover());
                        let _ = ui.interact(
                            r.with_min_x(44.),
                            ui.scope_id().with(("play", i)),
                            Sense::click(),
                        );
                    }
                    if dragging && !ui.input(|i| i.pointer.primary_down()) {
                        drop_at = ui.input(|i| i.pointer.interact_pos());
                    }
                });
            assert!(out.state.clamped_offset().y < 1.);
        });
        output.textures_delta.clear();
    };
    frame(vec![]);
    frame(vec![]);
    frame(touch(TouchPhase::Start, 480.));
    frame(touch(TouchPhase::Move, 400.));
    frame(touch(TouchPhase::Move, 320.));
    frame(touch(TouchPhase::End, 320.));
    assert_eq!(drop_at, Some(pos2(22., 320.)));
}

#[test]
fn keyboard_keeps_phone_controls() {
    let ctx = Context::default();
    let mut layout = layout::Layout::default();
    for h in [800., 320., 800.] {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(412., h))),
            ..Default::default()
        };
        layout.adapt_input(&ctx, &mut raw);
        assert!(layout.portrait);
    }
}

#[test]
fn mini_player_buttons_are_separate_touch_targets() {
    for w in [320., 360., 412., 480., 600., 800.] {
        let card = Rect::from_min_size(pos2(8., 10.), vec2(w - 16., 62.));
        let slots = [0., 1., 2.].map(|i| layout::mini_slot(card, i));
        for r in slots {
            assert!(card.contains_rect(r) && r.size().min_elem() >= 48.);
            assert_eq!(slots.iter().filter(|s| s.contains(r.center())).count(), 1);
        }
        assert!(slots.windows(2).all(|pair| pair[0].left() >= pair[1].right()));
        assert!(slots[2].left() - card.left() >= 140.);
    }
}

#[test]
fn press_animation_reverses_and_settles() {
    let ctx = Context::default();
    let frame = |t, down| {
        let mut value = 0.;
        let mut output = ctx.run_ui(RawInput {time: Some(t), ..Default::default()}, |ui| {
            value = layout::feedback(ui.ctx(), ui.scope_id(), down);
        });
        output.textures_delta.clear();
        value
    };
    assert_eq!(frame(0., false), 0.);
    let first = frame(0.03, true);
    let second = frame(0.07, true);
    assert!(first < second && second < 1.);
    assert!(frame(0.10, false) < second);
    for n in 1..16 { frame(0.1 + n as f64 / 60., false); }
    assert_eq!(frame(0.4, false), 0.);
}

#[test]
fn rapid_taps_trigger_only_the_intended_mini_player_button() {
    for w in [360., 412., 480., 800.] {
        let ctx = Context::default();
        let mut layout = layout::Layout::default();
        let card = Rect::from_min_size(pos2(8., 600.), vec2(w - 16., 62.));
        let slots = [0., 1., 2.].map(|i| layout::mini_slot(card, i));
        let mut hits = vec![];
        let mut frame = |events| {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 1000.))),
                events,
                ..Default::default()
            };
            layout.adapt_input(&ctx, &mut raw);
            let mut output = ctx.run_ui(raw, |ui| {
                for (i, r) in slots.iter().enumerate() {
                    if ui.interact(*r, ui.scope_id().with(i), Sense::click()).clicked() {
                        hits.push(i);
                    }
                }
            });
            output.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![]);
        for i in [2, 1, 0, 2] {
            let p = slots[i].center();
            let mut events = touch_at(TouchPhase::Start, p);
            events.extend(touch_at(TouchPhase::End, p));
            frame(events);
            frame(vec![]);
        }
        assert_eq!(hits, [2, 1, 0, 2]);
    }
}

#[test]
fn vertical_swipes_over_settings_never_change_a_slider() {
    use egui::scroll_area::{DragScroll, ScrollSource};
    use TouchPhase::*;
    let ctx = Context::default();
    let mut layout = layout::Layout::default();
    let mut changes = 0;
    let mut frame = |events| {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(360., 740.))),
            events, ..Default::default()
        };
        layout.adapt_input(&ctx, &mut raw);
        let mut offset = 0.;
        let mut output = ctx.run_ui(raw, |ui| {
            let out = egui::ScrollArea::vertical()
                .scroll_source(ScrollSource { drag: DragScroll::Always, ..Default::default() })
                .show(ui, |ui| {
                    for _ in 0..50 {
                        let (_, resp) = ui.allocate_exact_size(vec2(320., 60.), Sense::click());
                        if layout::slider_touch(&resp).is_some() { changes += 1; }
                    }
                });
            offset = out.state.clamped_offset().y;
        });
        output.textures_delta.clear();
        (changes, offset, ctx.input(|i| i.pointer.primary_down()))
    };
    frame(vec![]);
    frame(vec![]);
    frame(touch(Start, 480.));
    let cancel = vec![touch(Cancel, 480.)[0].clone(), Event::PointerGone];
    assert_eq!(frame(cancel), (0, 0., false));
    frame(touch(Start, 480.));
    frame(touch_at(Move, pos2(230., 481.)));
    assert!(frame(touch_at(End, pos2(230., 481.))).0 > 0);
    let count = frame(vec![]).0;
    frame([touch(Start, 500.), touch(End, 360.)].concat());
    frame(vec![]);
    let after = frame(vec![]);
    assert_eq!(after.0, count);
    assert!(after.1 > 80., "{after:?}");
    frame(touch(Start, 400.));
    frame(touch(Move, 320.));
    let up = frame(touch(Move, 260.));
    let down = frame(touch(Move, 380.));
    assert!(down.1 < up.1, "{up:?} {down:?}");
    assert_eq!(frame(touch(End, 380.)).0, count);
}

#[test]
fn filters_scroll_sideways_or_pass_vertical_swipes_to_home() {
    use egui::scroll_area::{DragScroll, ScrollSource};
    use TouchPhase::*;
    for width in [320., 360., 412., 480.] {
        assert!(layout::menu_width(width, 900.) <= width - 48.);
        let ctx = Context::default();
        let mut layout = layout::Layout::default();
        let mut hits = 0;
        let mut frame = |events| {
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 650.))),
                events, ..Default::default()
            };
            layout.adapt_input(&ctx, &mut raw);
            let mut offset = egui::Vec2::ZERO;
            let mut output = ctx.run_ui(raw, |ui| {
                ui.set_max_size(vec2(width, 650.));
                let out = egui::ScrollArea::vertical()
                    .scroll_source(ScrollSource { drag: DragScroll::Always, ..Default::default() })
                    .show(ui, |ui| {
                        ui.add_space(180.);
                        offset.x = layout::filter_strip(ui, |ui| {
                            for _ in 0..10 {
                                let (_, b) = ui.allocate_exact_size(vec2(104., 48.), Sense::click());
                                if b.clicked() { hits += 1; }
                            }
                        });
                        ui.add_space(1200.);
                    });
                offset.y = out.state.clamped_offset().y;
            });
            output.textures_delta.clear();
            (offset, hits)
        };
        frame(vec![]);
        frame(vec![]);
        frame(touch_at(Start, pos2(230., 204.)));
        frame(touch_at(Move, pos2(90., 202.)));
        let (side, _) = frame(touch_at(End, pos2(90., 202.)));
        assert!(side.x > 90. && side.y < 2., "{side:?}");
        frame(touch(Start, 206.));
        frame(touch(Move, 90.));
        let (up, hits) = frame(touch(End, 90.));
        assert!(up.y > 70. && (up.x - side.x).abs() < 2., "{up:?}");
        assert_eq!(hits, 0);
    }
}
