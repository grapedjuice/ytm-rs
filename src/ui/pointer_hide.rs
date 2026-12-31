//! Full screen hides the mouse pointer once it has been still for a moment, as video
//! players do. Any move, click or scroll brings it back at once.

/// How long the pointer stays still before it goes: the same as full screen's controls.
pub(super) const STILL_SECS: f64 = 2.5;

fn since_id() -> egui::Id {
    egui::Id::unique("pointer-hide-since")
}

fn kept_id() -> egui::Id {
    egui::Id::unique("pointer-hide-kept")
}

fn noted_id() -> egui::Id {
    egui::Id::unique("pointer-hide-noted")
}

/// For this frame the pointer stays: it's resting on controls that stay up for it.
pub(super) fn keep(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(kept_id(), true));
}

fn wheeled_id() -> egui::Id {
    egui::Id::unique("pointer-hide-wheeled")
}

fn is_pointer_event(e: &egui::Event) -> bool {
    matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. } | egui::Event::MouseWheel { .. } | egui::Event::Touch { .. })
}

/// The frame's input as the window sent it, before the wheel over a cover or seek bar is
/// taken for the volume or the song's place and never reaches egui.
pub(super) fn note_input(ctx: &egui::Context, events: &[egui::Event]) {
    if events.iter().any(is_pointer_event) {
        ctx.data_mut(|d| d.insert_temp(noted_id(), true));
    }
    if events.iter().any(|e| matches!(e, egui::Event::MouseWheel { .. })) {
        ctx.data_mut(|d| d.insert_temp(wheeled_id(), true));
    }
}

/// Whether the wheel turned this frame, also where it was taken for the volume or the song.
pub(super) fn wheeled(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(wheeled_id())).unwrap_or(false)
}

/// Whether the mouse moved, clicked or scrolled this frame, or has a button held.
pub(super) fn stirred(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(noted_id())).unwrap_or(false)
        || ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_down() || i.events.iter().any(is_pointer_event))
}

/// What the pointer does this frame.
#[derive(Debug, PartialEq)]
enum Pointer {
    /// Shown, and nothing to check for.
    Shown,
    /// Shown, to go once it has stayed still this many more seconds.
    Wait(f64),
    Hidden,
}

/// From when it's been still (`since`), whether it may hide at all (`allowed`), and whether
/// it moved, or something holds it, this frame (`stirred`).
fn decide(since: &mut Option<f64>, allowed: bool, stirred: bool, now: f64) -> Pointer {
    if !allowed {
        *since = None;
        return Pointer::Shown;
    }
    if stirred {
        *since = Some(now);
    }
    let still = now - *since.get_or_insert(now);
    if still >= STILL_SECS { Pointer::Hidden } else { Pointer::Wait(STILL_SECS - still) }
}

/// After everything's drawn, so it wins over a hover's hand.
pub(super) fn after_frame(ctx: &egui::Context, fullscreen: bool, dialog: bool, autoscroll: bool, now: f64) {
    let stirred = stirred(ctx);
    let kept = ctx.data_mut(|d| {
        d.remove::<bool>(noted_id());
        d.remove::<bool>(wheeled_id());
        d.remove_temp::<bool>(kept_id())
    })
    .unwrap_or(false);
    let (inside, focused) = ctx.input(|i| (i.pointer.hover_pos().is_some(), i.viewport().focused != Some(false)));
    // Not while something's waiting on it: a menu, a dialog, typing.
    let busy = dialog || egui::Popup::is_any_open(ctx) || ctx.memory(|m| m.top_modal_layer()).is_some() || ctx.text_edit_focused() || autoscroll;
    let allowed = fullscreen && inside && focused && !busy;
    let mut since = ctx.data(|d| d.get_temp::<f64>(since_id()));
    let verdict = decide(&mut since, allowed, stirred || kept, now);
    ctx.data_mut(|d| match since {
        Some(t) => {
            d.insert_temp(since_id(), t);
        }
        None => d.remove::<f64>(since_id()),
    });
    match verdict {
        Pointer::Shown => {}
        // An idle window draws nothing more by itself: come back when it's time.
        Pointer::Wait(secs) => ctx.request_repaint_after(std::time::Duration::from_secs_f64(secs + 0.02)),
        Pointer::Hidden => ctx.set_cursor_icon(egui::CursorIcon::None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_after_staying_still() {
        let mut since = None;
        assert_eq!(decide(&mut since, true, false, 10.0), Pointer::Wait(STILL_SECS));
        assert_eq!(decide(&mut since, true, false, 11.0), Pointer::Wait(STILL_SECS - 1.0));
        assert_eq!(decide(&mut since, true, false, 10.0 + STILL_SECS), Pointer::Hidden);
        assert_eq!(decide(&mut since, true, false, 20.0), Pointer::Hidden);
    }

    #[test]
    fn a_move_brings_it_back_and_starts_over() {
        let mut since = Some(0.0);
        assert_eq!(decide(&mut since, true, false, 5.0), Pointer::Hidden);
        assert_eq!(decide(&mut since, true, true, 6.0), Pointer::Wait(STILL_SECS));
        assert_eq!(decide(&mut since, true, false, 7.0), Pointer::Wait(STILL_SECS - 1.0));
    }

    #[test]
    fn shown_while_not_allowed_and_counts_from_when_it_is_again() {
        let mut since = Some(0.0);
        // Out of full screen, a menu open, the window in the background…
        assert_eq!(decide(&mut since, false, false, 5.0), Pointer::Shown);
        assert_eq!(since, None);
        // …and back: not gone at once, but a full wait from now.
        assert_eq!(decide(&mut since, true, false, 9.0), Pointer::Wait(STILL_SECS));
        assert_eq!(decide(&mut since, true, false, 9.0 + STILL_SECS), Pointer::Hidden);
    }

    #[test]
    fn held_stays_shown() {
        // A button held (dragging the seek bar) or resting on controls: shown however long.
        let mut since = None;
        for t in 0..10 {
            assert_eq!(decide(&mut since, true, true, f64::from(t)), Pointer::Wait(STILL_SECS));
        }
    }
}
