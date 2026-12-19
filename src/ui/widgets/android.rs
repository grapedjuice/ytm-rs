//! Single touch target for the song, separate from the drag handle and menu.
use super::*;

pub(super) fn song(
    ui: &mut Ui,
    t: &Track,
    o: &RowOpts,
    acts: &mut Vec<Action>,
    reorder: bool,
) -> Response {
    let (row, base) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            touch_height(crate::preset::active().app.row_look.height),
        ),
        Sense::hover(),
    );
    if !ui.is_rect_visible(row) {
        return base;
    }
    let handle = if reorder { 44.0 } else { 0.0 };
    let area = row
        .with_min_x(row.left() + handle)
        .with_max_x(row.right() - 48.0);
    let response = named(
        ui.interact(area, base.id.with("play"), Sense::click()),
        &song_name(&t.title, t.explicit),
    );
    if response.is_pointer_button_down_on() || o.current || o.selected == Some(true) {
        ui.painter().rect_filled(
            row,
            10.0,
            theme::glass(if response.is_pointer_button_down_on() {
                0.15
            } else {
                0.08
            }),
        );
    }
    let mut x = area.left() + 4.0;
    let cy = row.center().y;
    if reorder {
        for dy in [-4.0, 0.0, 4.0] {
            ui.painter().hline(
                row.left() + 12.0..=row.left() + 30.0,
                cy + dy,
                egui::Stroke::new(1.6, theme::text_dim()),
            );
        }
    }
    if let Some(selected) = o.selected {
        checkbox(
            ui,
            base.id.with("pick"),
            pos2(x + 10.0, cy),
            selected,
            false,
            response.is_pointer_button_down_on(),
        );
        x += 30.0;
    }
    let cover = if let Some(n) = o.number {
        let r = Rect::from_center_size(pos2(x + 13.0, cy), Vec2::splat(26.0));
        if !o.current {
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                n.to_string(),
                theme::regular(14.0),
                theme::text_dim(),
            );
        }
        x += 36.0;
        r
    } else {
        let art = Rect::from_center_size(pos2(x + 24.0, cy), Vec2::splat(48.0));
        paint_song_cover_zoomed(
            ui,
            art,
            t,
            7.0,
            1.0,
            (48.0 * ui.ctx().pixels_per_point()) as u32,
        );
        if o.pick {
            let play = named(
                ui.interact(art, base.id.with("cover"), Sense::click()),
                crate::tr!("ui-play"),
            );
            if play.clicked() {
                acts.push(Action::Play(vec![t.clone()], 0));
            }
        }
        x += 58.0;
        art
    };
    if o.current {
        if o.number.is_none() {
            ui.painter().rect_filled(cover, 7.0, theme::shade(0.5));
        }
        equalizer(
            ui,
            Rect::from_center_size(cover.center(), Vec2::splat(19.0)),
            o.time,
            o.playing,
            o.accent,
        );
    }
    if response.clicked() {
        let on_art = !o.pick
            && o.selected.is_none()
            && response
                .interact_pointer_pos()
                .is_some_and(|p| cover.contains(p));
        ui.data_mut(|d| d.insert_temp(response.id.with("on-play"), on_art));
    }
    let width = (area.right() - x - 2.0).max(10.0);
    let color = if o.hidden {
        theme::text_dim()
    } else if o.current && theme::light() {
        theme::deepen(o.accent, theme::bg(), 4.5)
    } else if o.current {
        o.accent
    } else {
        theme::text()
    };
    let name = song_name(&t.title, t.explicit);
    let title = galley_wrapped_based(ui, &name, theme::semibold(15.0), color, width, 2, ui_base());
    let byline = o.added.clone().unwrap_or_else(|| t.artist_line());
    let y = cy - (title.size().y + 19.0) / 2.0;
    let sub_y = y + title.size().y + 2.0;
    ui.painter().galley(pos2(x, y), title, color);
    if crate::downloads::is_listed(t) {
        download_mark(ui, x, sub_y + 8.0, 1.0);
        x += DOWNLOAD_MARK_W;
    }
    let mut right = area.right() - 2.0;
    if let Some(duration) = t.duration {
        let time = ui.painter().text(
            pos2(right, sub_y),
            Align2::RIGHT_TOP,
            super::super::fmt_time(duration),
            theme::regular(12.5),
            theme::text_dim(),
        );
        right = time.left() - 6.0;
    }
    if right > x + 12.0 {
        text_at(
            ui,
            pos2(x, sub_y),
            &byline,
            theme::regular(13.0),
            theme::text_dim(),
            right - x,
        );
    }
    let more = more_button(
        ui,
        row.with_min_x(row.right() - 48.0),
        base.id.with("more"),
        crate::tr!("ui-song-options"),
    );
    menu_popup(&more)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            song_menu(
                ui,
                t,
                None,
                o.liked,
                o.remove.as_ref(),
                o.queue_remove,
                acts,
            )
        });
    response
}
