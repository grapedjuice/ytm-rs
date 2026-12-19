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
    let p = pos2(172., y);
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
