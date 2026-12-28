use crate::model::{AppView, RepeatMode, SkinStyle, Track, format_time};
use crate::theme::{SkinPalette, mix};
use crate::ui::widgets::{
    IconKind, draw_cover, draw_logo_wave, font_bold, font_med, font_mono, font_reg, icon_button,
    paint_radial_glow, play_circle_button, seekbar, volume_slider, waveform_seekbar,
};
use egui::{
    Align, Align2, Color32, CornerRadius, Layout, RichText, Sense, TextureHandle, Ui, Vec2, pos2,
    vec2,
};

pub struct PlayerViewState<'a> {
    pub track: Option<&'a Track>,
    pub cover: Option<&'a TextureHandle>,
    pub glow_color: Option<Color32>,
    pub playing: bool,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub favorite: bool,
    pub eq_enabled: bool,
    pub skin: SkinStyle,
    pub waveform: &'a [f32],
    pub waveform_enabled: bool,
    pub show_tech_badge: bool,
    pub live_level: f32,
}

#[derive(Default)]
pub struct PlayerActions {
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub seek_frac: Option<f32>,
    pub set_volume: Option<f32>,
    pub toggle_mute: bool,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub toggle_favorite: bool,
    pub add_folder: bool,
    pub open_view: Option<AppView>,
}

/// Calm, full-screen Now Playing view: ONLY the playing track.
pub fn render_player(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    let mut act = PlayerActions::default();
    let full = ui.max_rect();

    // Very soft ambient wash derived from theme/cover (Spotify & Yandex only)
    if let Some(gc) = st.glow_color {
        paint_radial_glow(
            ui.painter(),
            pos2(full.center().x, full.top() + full.height() * 0.26),
            full.width().max(full.height()) * 0.62,
            gc,
            if pal.dark { 0.14 } else { 0.10 },
        );
    }

    let content_w = (full.width() - 56.0).clamp(260.0, 410.0);

    // Quiet top bar: AIzbik + Search + Settings
    let header_rect = egui::Rect::from_min_size(
        pos2(full.center().x - content_w * 0.5, full.top() + 18.0),
        vec2(content_w, 32.0),
    );
    let mut h_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let (logo_r, _) = h_ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
    draw_logo_wave(
        h_ui.painter(),
        logo_r,
        pal.accent,
        if st.playing { st.live_level } else { 0.0 },
        1.9,
    );
    h_ui.add_space(6.0);
    h_ui.label(
        RichText::new("AIzbik")
            .font(font_bold(14.5))
            .color(pal.text),
    );
    h_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if icon_button(
            ui,
            IconKind::Sliders,
            32.0,
            16.0,
            pal.icon_dim,
            pal.pill_on,
            "Звук и тема",
        )
        .clicked()
        {
            act.open_view = Some(AppView::Settings);
        }
        ui.add_space(4.0);
        if icon_button(
            ui,
            IconKind::Search,
            32.0,
            16.0,
            pal.icon_dim,
            pal.pill_on,
            "Поиск и медиатека (Ctrl+F)",
        )
        .clicked()
        {
            act.open_view = Some(AppView::Search);
        }
    });

    // Vertically centered track focus stack
    let bottom_bar_h = 54.0;
    let body_top = header_rect.bottom() + 10.0;
    let body_bottom = full.bottom() - bottom_bar_h - 10.0;
    let body_h = (body_bottom - body_top).max(360.0);

    let wf_h = if st.skin == SkinStyle::SoundCloud {
        56.0
    } else if st.waveform_enabled {
        42.0
    } else {
        24.0
    };
    let badge_h = if st.show_tech_badge && st.track.is_some() {
        24.0
    } else {
        0.0
    };
    let cover_size = (body_h - (22.0 + 52.0 + badge_h + 18.0 + wf_h + 18.0 + 18.0 + 64.0 + 8.0))
        .min(content_w - 16.0)
        .clamp(180.0, 340.0);
    let stack_h = cover_size + 22.0 + 52.0 + badge_h + 18.0 + wf_h + 18.0 + 18.0 + 64.0;
    let stack_top = body_top + ((body_h - stack_h) * 0.48).max(0.0);

    let stack_rect = egui::Rect::from_min_size(
        pos2(full.center().x - content_w * 0.5, stack_top),
        vec2(content_w, stack_h + 24.0),
    );
    let mut s_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(stack_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    s_ui.set_max_width(content_w);

    let rounding = match st.skin {
        SkinStyle::Spotify => 10,
        SkinStyle::Yandex => 24,
        SkinStyle::SoundCloud => 8,
    };
    draw_cover(
        &mut s_ui,
        cover_size,
        rounding,
        st.cover,
        pal,
        if st.playing { st.live_level } else { 0.0 },
        st.glow_color,
    );

    s_ui.add_space(22.0);

    // Title + Artist + Favorite
    s_ui.allocate_ui_with_layout(
        vec2(content_w, 52.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.vertical(|ui| {
                ui.set_max_width(content_w - 44.0);
                let (title, artist) = match st.track {
                    Some(t) => (t.display_title(), t.display_artist()),
                    None => ("Ничего не играет", "Открой поиск или перетащи файлы"),
                };
                ui.add(
                    egui::Label::new(RichText::new(title).font(font_bold(21.0)).color(pal.text))
                        .truncate(),
                );
                ui.add_space(3.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(artist)
                            .font(font_reg(14.0))
                            .color(pal.text_2),
                    )
                    .truncate(),
                );
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if st.track.is_some() {
                    let (kind, col) = if st.favorite {
                        (IconKind::HeartFilled, pal.accent)
                    } else {
                        (IconKind::Heart, pal.icon_dim)
                    };
                    if icon_button(ui, kind, 36.0, 19.0, col, pal.pill_on, "Избранное").clicked() {
                        act.toggle_favorite = true;
                    }
                } else if icon_button(
                    ui,
                    IconKind::FolderPlus,
                    36.0,
                    19.0,
                    pal.accent,
                    pal.pill_on,
                    "Выбрать папку с музыкой",
                )
                .clicked()
                {
                    act.add_folder = true;
                }
            });
        },
    );

    if st.show_tech_badge
        && let Some(track) = st.track
    {
        let mut badges = Vec::new();
        let tech = track.tech_badge();
        if !tech.is_empty() {
            badges.push(tech);
        }
        if (st.speed - 1.0).abs() > 0.01 {
            badges.push(format!("{:.2}×", st.speed));
        }
        if st.eq_enabled {
            badges.push("EQ".to_string());
        }
        if !badges.is_empty() {
            s_ui.add_space(4.0);
            s_ui.allocate_ui_with_layout(
                vec2(content_w, 20.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    let bg = mix(pal.surface, pal.text, 0.06);
                    for b in badges {
                        let f = font_med(10.5);
                        let g = ui.painter().layout_no_wrap(b.clone(), f.clone(), pal.text_2);
                        let (r, _) =
                            ui.allocate_exact_size(vec2(g.size().x + 12.0, 18.0), Sense::hover());
                        ui.painter().rect_filled(r, CornerRadius::same(9), bg);
                        ui.painter()
                            .text(r.center(), Align2::CENTER_CENTER, b, f, pal.text_2);
                        ui.add_space(4.0);
                    }
                },
            );
        }
    }

    s_ui.add_space(18.0);

    // Seekbar / SoundCloud Waveform
    let dur = if st.duration_sec > 0.0 {
        st.duration_sec
    } else {
        st.track.map(|t| t.duration_sec as f64).unwrap_or(0.0)
    };
    let progress = if dur > 0.0 {
        (st.position_sec / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };

    let use_waveform = st.skin == SkinStyle::SoundCloud || st.waveform_enabled;
    if use_waveform {
        if let Some(f) = waveform_seekbar(
            &mut s_ui,
            content_w,
            wf_h,
            st.waveform,
            progress,
            dur,
            pal,
            if st.playing { st.live_level } else { 0.0 },
        ) {
            act.seek_frac = Some(f);
        }
    } else if let Some(f) = seekbar(&mut s_ui, content_w, progress, dur, pal) {
        act.seek_frac = Some(f);
    }

    s_ui.add_space(2.0);
    s_ui.allocate_ui_with_layout(
        vec2(content_w, 16.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.label(
                RichText::new(format_time(st.position_sec))
                    .font(font_mono(11.0))
                    .color(pal.text_2),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(format_time(dur))
                        .font(font_mono(11.0))
                        .color(pal.text_2),
                );
            });
        },
    );

    s_ui.add_space(18.0);

    // Main transport
    s_ui.allocate_ui_with_layout(
        vec2(content_w, 64.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            let side_gap = ((content_w - 64.0 - 42.0 * 2.0 - 36.0 * 2.0) / 4.0).max(4.0);

            let shuf_col = if st.shuffle { pal.accent } else { pal.icon_dim };
            let shuf_resp = icon_button(
                ui,
                IconKind::Shuffle,
                36.0,
                18.0,
                shuf_col,
                pal.pill_on,
                "Перемешать (S)",
            );
            if st.shuffle {
                ui.painter().circle_filled(
                    shuf_resp.rect.center_bottom() + vec2(0.0, 2.0),
                    2.0,
                    pal.accent,
                );
            }
            if shuf_resp.clicked() {
                act.toggle_shuffle = true;
            }

            ui.add_space(side_gap);

            if icon_button(
                ui,
                IconKind::Prev,
                42.0,
                22.0,
                pal.icon,
                pal.pill_on,
                "Предыдущий (←)",
            )
            .clicked()
            {
                act.prev = true;
            }

            ui.add_space(side_gap);

            if play_circle_button(ui, st.playing, 64.0, pal.play_bg, pal.play_icon)
                .on_hover_text("Пауза / Воспр. (Space)")
                .clicked()
            {
                act.toggle_play = true;
            }

            ui.add_space(side_gap);

            if icon_button(
                ui,
                IconKind::Next,
                42.0,
                22.0,
                pal.icon,
                pal.pill_on,
                "Следующий (→)",
            )
            .clicked()
            {
                act.next = true;
            }

            ui.add_space(side_gap);

            let (rep_kind, rep_col) = match st.repeat {
                RepeatMode::Off => (IconKind::Repeat, pal.icon_dim),
                RepeatMode::All => (IconKind::Repeat, pal.accent),
                RepeatMode::One => (IconKind::RepeatOne, pal.accent),
            };
            let rep_resp = icon_button(
                ui,
                rep_kind,
                36.0,
                18.0,
                rep_col,
                pal.pill_on,
                &format!("Повтор: {} (R)", st.repeat.label()),
            );
            if !matches!(st.repeat, RepeatMode::Off) {
                ui.painter().circle_filled(
                    rep_resp.rect.center_bottom() + vec2(0.0, 2.0),
                    2.0,
                    pal.accent,
                );
            }
            if rep_resp.clicked() {
                act.cycle_repeat = true;
            }
        },
    );

    // Bottom quiet utility strip: Volume on left, Lyrics / Queue / Playlists on right
    let bot_rect = egui::Rect::from_min_size(
        pos2(full.center().x - content_w * 0.5, full.bottom() - bottom_bar_h),
        vec2(content_w, 34.0),
    );
    let mut b_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bot_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let vol_icon = if st.muted || st.volume < 0.01 {
        IconKind::Muted
    } else if st.volume < 0.45 {
        IconKind::VolumeLow
    } else {
        IconKind::Volume
    };
    if icon_button(
        &mut b_ui,
        vol_icon,
        28.0,
        15.0,
        pal.icon_dim,
        pal.pill_on,
        "Без звука (M)",
    )
    .clicked()
    {
        act.toggle_mute = true;
    }
    b_ui.add_space(2.0);
    if let Some(v) = volume_slider(
        &mut b_ui,
        (content_w * 0.34).clamp(76.0, 130.0),
        if st.muted { 0.0 } else { st.volume },
        pal,
    ) {
        act.set_volume = Some(v);
    }

    b_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if icon_button(
            ui,
            IconKind::Playlist,
            32.0,
            16.0,
            pal.icon_dim,
            pal.pill_on,
            "Плейлисты",
        )
        .clicked()
        {
            act.open_view = Some(AppView::Playlists);
        }
        ui.add_space(2.0);
        if icon_button(
            ui,
            IconKind::Queue,
            32.0,
            16.0,
            pal.icon_dim,
            pal.pill_on,
            "Очередь (Q)",
        )
        .clicked()
        {
            act.open_view = Some(AppView::Queue);
        }
        ui.add_space(2.0);
        if icon_button(
            ui,
            IconKind::Lyrics,
            32.0,
            16.0,
            pal.icon_dim,
            pal.pill_on,
            "Текст песни (L)",
        )
        .clicked()
        {
            act.open_view = Some(AppView::Lyrics);
        }
    });

    act
}
