use crate::model::{RepeatMode, SkinStyle, Track, format_time};
use crate::theme::{SkinPalette, with_alpha};
use crate::ui::widgets::{
    IconKind, draw_cover, draw_logo_wave, font_bold, font_med, font_mono, font_reg, icon_button,
    paint_radial_glow, play_circle_button, seekbar, volume_slider, waveform_seekbar,
};
use egui::{
    Align, Align2, Color32, CornerRadius, Layout, RichText, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2, pos2, vec2,
};

pub struct PlayerViewState<'a> {
    pub track: Option<&'a Track>,
    pub cover: Option<&'a TextureHandle>,
    pub glow_color: Color32,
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
    pub set_skin: Option<SkinStyle>,
}

pub fn render_player(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    let mut act = PlayerActions::default();
    let avail = ui.available_size();
    let pad_x = 24.0f32;
    let content_w = (avail.x - pad_x * 2.0).clamp(260.0, 420.0);

    // Subtle full-card skin wash
    let card_rect = ui.max_rect();
    if st.skin != SkinStyle::Mono {
        paint_radial_glow(
            ui.painter(),
            pos2(card_rect.center().x, card_rect.top() + card_rect.height() * 0.28),
            card_rect.width().max(card_rect.height()) * 0.65,
            st.glow_color,
            if pal.dark { 0.14 } else { 0.10 },
        );
    }

    ui.vertical_centered(|ui| {
        ui.set_max_width(content_w);
        ui.add_space(16.0);

        // Top row: Logo + direct skin segmented switcher (one-click, no cycling guesswork!)
        ui.allocate_ui_with_layout(
            vec2(content_w, 30.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::hover());
                draw_logo_wave(
                    ui.painter(),
                    logo_rect,
                    if st.skin == SkinStyle::Mono {
                        pal.text
                    } else {
                        pal.accent
                    },
                    if st.playing { st.live_level } else { 0.0 },
                    2.1,
                );
                ui.add_space(5.0);
                ui.label(
                    RichText::new("AIzbik")
                        .font(font_bold(15.0))
                        .color(pal.text),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // Compact sleek 4-dot skin switcher
                    let seg_w = 104.0;
                    let seg_h = 26.0;
                    let (seg_rect, _) = ui.allocate_exact_size(vec2(seg_w, seg_h), Sense::hover());
                    ui.painter()
                        .rect_filled(seg_rect, CornerRadius::same(13), with_alpha(pal.text, 0.06));
                    ui.painter().rect_stroke(
                        seg_rect,
                        CornerRadius::same(13),
                        Stroke::new(1.0, pal.stroke),
                        StrokeKind::Inside,
                    );
                    let cell_w = seg_w / 4.0;
                    for (idx, skin) in SkinStyle::ALL.iter().enumerate() {
                        let cell = egui::Rect::from_min_size(
                            pos2(seg_rect.left() + idx as f32 * cell_w, seg_rect.top()),
                            vec2(cell_w, seg_h),
                        );
                        let resp = ui.interact(
                            cell,
                            ui.id().with(("skin_dot", idx)),
                            Sense::click(),
                        );
                        let selected = st.skin == *skin;
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        let dot_col = match skin {
                            SkinStyle::Mono => Color32::from_rgb(0xE2, 0xE2, 0xE2),
                            SkinStyle::Spotify => Color32::from_rgb(0x1E, 0xD7, 0x60),
                            SkinStyle::Yandex => Color32::from_rgb(0xFF, 0xDD, 0x00),
                            SkinStyle::SoundCloud => Color32::from_rgb(0xFF, 0x55, 0x00),
                        };
                        if selected {
                            ui.painter().rect_filled(
                                cell.shrink(2.5),
                                CornerRadius::same(11),
                                with_alpha(pal.text, if pal.dark { 0.14 } else { 0.10 }),
                            );
                        }
                        let r = if selected {
                            5.0
                        } else if resp.hovered() {
                            4.5
                        } else {
                            3.5
                        };
                        ui.painter().circle_filled(
                            cell.center(),
                            r,
                            if selected || resp.hovered() {
                                dot_col
                            } else {
                                with_alpha(dot_col, 0.55)
                            },
                        );
                        if resp.on_hover_text(skin.label()).clicked() && !selected {
                            act.set_skin = Some(*skin);
                        }
                    }
                });
            },
        );

        ui.add_space(20.0);

        // Cover art — generous, centered, skin-specific rounding
        let reserved_h = if st.skin == SkinStyle::SoundCloud {
            340.0
        } else {
            314.0
        };
        let cover_size = (avail.y - reserved_h)
            .min(content_w - 28.0)
            .clamp(170.0, 290.0);
        let rounding = match st.skin {
            SkinStyle::Mono => 18,
            SkinStyle::Spotify => 8,
            SkinStyle::Yandex => 26,
            SkinStyle::SoundCloud => 10,
        };
        draw_cover(
            ui,
            cover_size,
            rounding,
            st.cover,
            pal,
            if st.playing { st.live_level } else { 0.0 },
            st.glow_color,
        );

        ui.add_space(22.0);

        // Title + Artist + Favorite heart
        ui.allocate_ui_with_layout(
            vec2(content_w, 52.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(content_w - 44.0);
                    let (title, artist) = match st.track {
                        Some(t) => (t.display_title(), t.display_artist()),
                        None => ("Нет трека", "Перетащи файлы или выбери папку"),
                    };
                    ui.add(
                        egui::Label::new(
                            RichText::new(title).font(font_bold(20.5)).color(pal.text),
                        )
                        .truncate(),
                    );
                    ui.add_space(2.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(artist).font(font_reg(14.0)).color(pal.text_2),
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
                        if icon_button(ui, kind, 36.0, 19.0, col, pal.pill_on, "Избранное")
                            .clicked()
                        {
                            act.toggle_favorite = true;
                        }
                    } else if icon_button(
                        ui,
                        IconKind::FolderPlus,
                        36.0,
                        19.0,
                        pal.accent,
                        pal.pill_on,
                        "Добавить папку",
                    )
                    .clicked()
                    {
                        act.add_folder = true;
                    }
                });
            },
        );

        // Subtle tech/speed/EQ badges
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
                ui.add_space(4.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    for b in badges {
                        let f = font_med(10.5);
                        let g = ui.painter().layout_no_wrap(b.clone(), f.clone(), pal.text_2);
                        let (r, _) = ui.allocate_exact_size(
                            vec2(g.size().x + 12.0, 19.0),
                            Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(9), with_alpha(pal.text, 0.07));
                        ui.painter()
                            .text(r.center(), Align2::CENTER_CENTER, b, f, pal.text_2);
                        ui.add_space(4.0);
                    }
                });
            }
        }

        ui.add_space(16.0);

        // Seekbar / Waveform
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
            let wf_h = if st.skin == SkinStyle::SoundCloud {
                56.0
            } else {
                42.0
            };
            if let Some(f) = waveform_seekbar(
                ui,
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
        } else if let Some(f) = seekbar(ui, content_w, progress, dur, pal) {
            act.seek_frac = Some(f);
        }

        ui.add_space(2.0);
        ui.allocate_ui_with_layout(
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

        ui.add_space(16.0);

        // Main transport row (generous hit targets, crisp balance)
        ui.allocate_ui_with_layout(
            vec2(content_w, 64.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let side_gap = ((content_w - 62.0 - 42.0 * 2.0 - 36.0 * 2.0) / 4.0).max(4.0);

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

                if play_circle_button(ui, st.playing, 62.0, pal.play_bg, pal.play_icon)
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

        ui.add_space(16.0);

        // Full-width calm volume row
        ui.allocate_ui_with_layout(
            vec2(content_w, 26.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let vol_icon = if st.muted || st.volume < 0.01 {
                    IconKind::Muted
                } else if st.volume < 0.45 {
                    IconKind::VolumeLow
                } else {
                    IconKind::Volume
                };
                if icon_button(
                    ui,
                    vol_icon,
                    28.0,
                    16.0,
                    pal.icon_dim,
                    pal.pill_on,
                    "Без звука (M)",
                )
                .clicked()
                {
                    act.toggle_mute = true;
                }
                ui.add_space(6.0);
                let slider_w = (content_w - 82.0).max(100.0);
                if let Some(v) = volume_slider(
                    ui,
                    slider_w,
                    if st.muted { 0.0 } else { st.volume },
                    pal,
                ) {
                    act.set_volume = Some(v);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let pct = if st.muted {
                        0
                    } else {
                        (st.volume * 100.0).round() as u32
                    };
                    ui.label(
                        RichText::new(format!("{pct}%"))
                            .font(font_mono(11.0))
                            .color(pal.text_2),
                    );
                });
            },
        );
    });

    act
}
