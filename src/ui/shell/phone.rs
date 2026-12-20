//! Touch controls for narrow Android windows. Use the same actions and queue as desktop.
use super::*;

pub(super) fn bar(app: &mut App, ui: &mut Ui) {
    let r = ui.max_rect();
    let accent = app.accent_color();
    let track = app.current().cloned();
    let expanded = app.np_open;
    let bottom = r.bottom();
    let cell = |i: usize, n: usize, y: f32, h: f32| {
        let w = r.width() / n as f32;
        Rect::from_min_size(pos2(r.left() + i as f32 * w, y), vec2(w, h))
    };
    if !expanded {
        let destinations = [
            (icon::HOUSE, crate::tr!("settings-home"), Page::Home),
            (icon::COMPASS, crate::tr!("nav-explore"), Page::Explore),
            (
                icon::LIBRARY,
                crate::tr!("nav-library"),
                Page::Library(LibTab::Playlists),
            ),
            (icon::USERS, crate::tr!("nav-listen-together"), Page::Jam),
            (icon::SETTINGS, crate::tr!("settings-title"), Page::Settings),
        ];
        for (i, (glyph, label, page)) in destinations.into_iter().enumerate() {
            let rect = cell(i, 5, bottom - 68.0, 68.0);
            let active = if app.settings_open {
                i == 4
            } else {
                page == app.page
                    || (i == 2 && matches!(app.page, Page::Library(_)))
                    || (i == 1 && matches!(app.page, Page::Mood(_) | Page::NewReleases))
            };
            let resp = named(
                ui.interact(rect, ui.scope_id().with(("destination", i)), Sense::click()),
                label,
            );
            let center = rect.center() - vec2(0.0, 9.0);
            let color = if active {
                theme::text()
            } else {
                theme::text_dim()
            };
            let pulse = crate::android::feedback(ui.ctx(), resp.id, active || resp.is_pointer_button_down_on());
            if pulse > 0.0 {
                ui.painter().rect_filled(
                    Rect::from_center_size(center, vec2(32.0 + 22.0 * pulse, 32.0)),
                    16.0,
                    theme::with_alpha(accent, 0.32 * pulse),
                );
            }
            icon_at(ui, center, glyph, 23.0, color);
            let text = widgets::galley_based(
                ui,
                label,
                theme::semibold(11.5),
                color,
                rect.width() - 4.0,
                widgets::ui_base(),
            );
            ui.painter().galley(
                rect.center() + vec2(0.0, 16.0) - text.size() / 2.0,
                text,
                color,
            );
            if resp.clicked() {
                app.queue_open = false;
                if active && i == 4 {
                    app.settings_open = false;
                } else if active && i == 0 {
                    app.refresh();
                } else {
                    app.actions.push(Action::Go(page));
                }
            }
        }
    }
    let Some(t) = track else { return };
    let status = app.audio.status.clone();
    let total = status
        .duration()
        .map(|d| d.as_secs_f32())
        .or(t.duration.map(|d| d as f32))
        .unwrap_or_default();
    let elapsed = app
        .seek_drag
        .unwrap_or(status.position_smooth().as_secs_f32())
        .min(total);
    let play = |app: &mut App, ui: &mut Ui, rect: Rect| {
        let playing = app.playing();
        let name = if playing {
            crate::tr!("ui-pause")
        } else {
            crate::tr!("ui-play")
        };
        let res = named(
            ui.interact(rect, ui.scope_id().with("mobile-play"), Sense::click()),
            name,
        );
        let c = rect.center();
        let radius = if expanded { 27.0 } else { 21.0 };
        ui.painter().circle_filled(
            c,
            radius * (1.0 - 0.1 * crate::android::feedback(ui.ctx(), res.id, res.is_pointer_button_down_on())),
            theme::text(),
        );
        if playing {
            widgets::pause_bars(ui, c, 8.0, theme::on_text());
        } else {
            widgets::play_triangle(ui, c, 8.5, theme::on_text());
        }
        if res.clicked() {
            app.toggle();
        }
    };
    let button = |ui: &mut Ui, rect: Rect, glyph: char, label: &str, active: bool| {
        let resp = named(
            ui.interact(rect, ui.scope_id().with(("mobile", glyph)), Sense::click()),
            label,
        );
        let pulse = crate::android::feedback(ui.ctx(), resp.id, resp.is_pointer_button_down_on());
        if pulse > 0.0 {
            ui.painter()
                .circle_filled(rect.center(), 18.0 + 4.0 * pulse, theme::glass(0.13 * pulse));
        }
        icon_at(
            ui,
            rect.center(),
            glyph,
            24.0,
            if active { accent } else { theme::text() },
        );
        resp.clicked()
    };
    let line = if expanded {
        let transport = |i| cell(i, 5, bottom - 118.0, 64.0);
        if button(
            ui,
            transport(0),
            icon::SHUFFLE,
            crate::tr!("ui-shuffle"),
            app.queue.shuffled(),
        ) {
            app.toggle_shuffle();
        }
        if button(
            ui,
            transport(1),
            icon::SKIP_BACK,
            crate::tr!("ui-previous"),
            false,
        ) {
            app.prev();
        }
        play(app, ui, transport(2));
        if button(
            ui,
            transport(3),
            icon::SKIP_FORWARD,
            crate::tr!("ui-next"),
            false,
        ) {
            app.next();
        }
        let repeat = app.queue.repeat;
        if button(
            ui,
            transport(4),
            if matches!(repeat, Repeat::One) {
                icon::REPEAT_1
            } else {
                icon::REPEAT
            },
            crate::tr!("ui-repeat"),
            !matches!(repeat, Repeat::Off),
        ) {
            app.queue.repeat = repeat.next();
        }
        let tool = |i| cell(i, 6, bottom - 54.0, 52.0);
        if button(
            ui,
            tool(0),
            icon::CHEVRON_DOWN,
            crate::tr!("ui-now-playing"),
            false,
        ) {
            app.actions.push(Action::OpenNowPlaying(false));
        }
        let liked = app.heard_liked();
        if button(ui, tool(1), icon::HEART, crate::tr!("ui-like"), liked)
            && let Some(a) = app.heard_like_action(!liked)
        {
            app.actions.push(a);
        }
        tempo_button(app, ui, tool(2), 22.0, 1.0, accent, 0.0);
        if button(
            ui,
            tool(3),
            icon::MIC_VOCAL,
            crate::tr!("settings-lyrics"),
            app.np_tab == NpTab::Lyrics,
        ) {
            app.toggle_lyrics();
        }
        if button(
            ui,
            tool(4),
            icon::LIST_MUSIC,
            crate::tr!("ui-queue"),
            app.queue_shown(),
        ) {
            app.toggle_queue();
        }
        let more = widgets::more_button(
            ui,
            tool(5),
            ui.scope_id().with("mobile-more"),
            crate::tr!("ui-song-options"),
        );
        widgets::menu_popup(&more)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .align(egui::RectAlign::TOP_END)
            .show(|ui| {
                let v = ui
                    .allocate_exact_size(
                        vec2(ui.available_width().clamp(180.0, 260.0), 48.0),
                        Sense::hover(),
                    )
                    .0;
                volume_slider(app, ui, v.shrink2(vec2(12.0, 0.0)), "mobile-volume");
                bar_song_menu(app, ui, &t, liked, None);
            });
        let hit = Rect::from_min_size(r.min + vec2(16.0, 0.0), vec2(r.width() - 32.0, 48.0));
        let resp = ui.interact(
            hit,
            ui.scope_id().with("mobile-seek"),
            Sense::click_and_drag(),
        );
        if total > 0.0
            && (resp.clicked() || resp.dragged() || resp.drag_stopped())
            && let Some(p) = resp.interact_pointer_pos()
        {
            let to = ((p.x - hit.left()) / hit.width()).clamp(0.0, 1.0) * total;
            if resp.dragged() {
                app.seek_drag = Some(to);
            } else {
                app.seek_drag = None;
                app.actions.push(Action::Seek(to));
            }
        }
        for (x, align, s) in [
            (hit.left(), Align2::LEFT_CENTER, elapsed),
            (hit.right(), Align2::RIGHT_CENTER, total),
        ] {
            ui.painter().text(
                pos2(x, hit.bottom() - 10.0),
                align,
                fmt_time(s as u32),
                theme::regular(12.0),
                theme::text_dim(),
            );
        }
        Rect::from_min_size(hit.min + vec2(0.0, 14.0), vec2(hit.width(), 4.0))
    } else {
        let card = r.with_max_y(bottom - 68.0).shrink2(vec2(8.0, 3.0));
        ui.painter().rect_filled(card, 14.0, theme::glass(0.09));
        let slot = |i| crate::android::mini_slot(card, i);
        let info = card.with_max_x(slot(2.0).left());
        let cover =
            Rect::from_center_size(pos2(info.left() + 32.0, info.center().y), Vec2::splat(46.0));
        paint_cover(ui, cover, &t.thumbs, 8.0, 1.0);
        let x = cover.right() + 10.0;
        let w = (info.right() - x).max(1.0);
        text_at(
            ui,
            pos2(x, info.center().y - 19.0),
            &t.title,
            theme::semibold(15.0),
            theme::text(),
            w,
        );
        text_at(
            ui,
            pos2(x, info.center().y + 1.0),
            &t.artist_line(),
            theme::regular(13.0),
            theme::text_dim(),
            w,
        );
        if named(
            ui.interact(info, ui.scope_id().with("mobile-expand"), Sense::click()),
            crate::tr!("ui-now-playing"),
        )
        .clicked()
        {
            app.actions.push(Action::OpenNowPlaying(true));
        }
        play(app, ui, slot(2.0));
        if button(
            ui,
            slot(1.0),
            icon::SKIP_FORWARD,
            crate::tr!("ui-next"),
            false,
        ) {
            app.next();
        }
        if button(
            ui,
            slot(0.0),
            icon::LIST_MUSIC,
            crate::tr!("ui-queue"),
            app.queue_open,
        ) {
            app.toggle_queue();
        }
        Rect::from_min_size(
            card.left_bottom() + vec2(12.0, -3.0),
            vec2(card.width() - 24.0, 2.0),
        )
    };
    if total > 0.0 {
        ui.painter().rect_filled(line, 2.0, theme::glass(0.14));
        let played = line.with_max_x(line.left() + line.width() * elapsed / total);
        ui.painter().rect_filled(played, 2.0, accent);
        if expanded {
            ui.painter()
                .circle_filled(played.right_center(), 7.0, accent);
        }
    }
}
