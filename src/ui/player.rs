use crate::model::{DrawerTab, RepeatMode, SkinStyle, Track, format_time};
use crate::theme::{SkinPalette, with_alpha};
use crate::ui::widgets::{
    IconKind, draw_cover, draw_logo_wave, icon_button, play_circle_button, seekbar, volume_slider,
    waveform_seekbar,
};
use egui::{Align, CornerRadius, FontId, Layout, RichText, TextureHandle, Ui, Vec2, vec2};

pub struct PlayerViewState<'a> {
    pub track: Option<&'a Track>,
    pub cover: Option<&'a TextureHandle>,
    pub waveform: &'a [f32],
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
    pub waveform_enabled: bool,
    pub show_tech_badge: bool,
    pub drawer_open: bool,
    pub active_tab: DrawerTab,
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
    pub open_tab: Option<DrawerTab>,
    pub toggle_drawer: bool,
    pub add_folder: bool,
    pub cycle_skin: bool,
}

pub fn render_player(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    let mut act = PlayerActions::default();
    let avail = ui.available_size();
    let pad_x = 26.0f32;
    let content_w = (avail.x - pad_x * 2.0).clamp(240.0, 440.0);

    ui.vertical_centered(|ui| {
        ui.set_max_width(content_w);
        ui.add_space(14.0);

        // Top header bar: AIzbik brand + skin chip + drawer toggle
        ui.allocate_ui_with_layout(
            vec2(content_w, 30.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                draw_logo_wave(
                    ui.painter(),
                    logo_rect,
                    if matches!(st.skin, SkinStyle::Mono) {
                        pal.text
                    } else {
                        pal.accent
                    },
                    if st.playing { st.live_level } else { 0.0 },
                    2.0,
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new("AIzbik")
                        .font(FontId::proportional(14.5))
                        .strong()
                        .color(pal.text),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let drawer_col = if st.drawer_open { pal.accent } else { pal.icon_dim };
                    if icon_button(
                        ui,
                        IconKind::PanelRight,
                        28.0,
                        16.0,
                        drawer_col,
                        pal.pill_on,
                        "Панель (Tab)",
                    )
                    .clicked()
                    {
                        act.toggle_drawer = true;
                    }

                    ui.add_space(4.0);
                    // Skin cycle badge
                    let skin_label = st.skin.label();
                    let font = FontId::proportional(11.0);
                    let galley = ui
                        .painter()
                        .layout_no_wrap(skin_label.to_string(), font.clone(), pal.text_2);
                    let (chip_rect, chip_resp) = ui.allocate_exact_size(
                        vec2(galley.size().x + 16.0, 22.0),
                        egui::Sense::click(),
                    );
                    if chip_resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        chip_rect,
                        CornerRadius::same(11),
                        if chip_resp.hovered() {
                            pal.pill_on
                        } else {
                            pal.pill
                        },
                    );
                    ui.painter().text(
                        chip_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        skin_label,
                        font,
                        pal.text_2,
                    );
                    if chip_resp
                        .on_hover_text("Сменить скин (Mono / Spotify / Яндекс / SoundCloud)")
                        .clicked()
                    {
                        act.cycle_skin = true;
                    }
                });
            },
        );

        ui.add_space(16.0);

        // Cover art — scaled cleanly to fit window height
        let reserved_h = if st.skin == SkinStyle::SoundCloud {
            345.0
        } else {
            310.0
        };
        let cover_size = (avail.y - reserved_h)
            .min(content_w - 16.0)
            .clamp(160.0, 320.0);
        let rounding = match st.skin {
            SkinStyle::Mono => 18,
            SkinStyle::Spotify => 10,
            SkinStyle::Yandex => 22,
            SkinStyle::SoundCloud => 8,
        };
        draw_cover(
            ui,
            cover_size,
            rounding,
            st.cover,
            pal,
            if st.playing { st.live_level } else { 0.0 },
        );

        ui.add_space(18.0);

        // Track title / artist + favorite heart
        ui.allocate_ui_with_layout(
            vec2(content_w, 52.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.vertical(|ui| {
                    ui.set_max_width(content_w - 40.0);
                    let (title, artist) = match st.track {
                        Some(t) => (t.display_title(), t.display_artist()),
                        None => ("Нет активного трека", "Перетащи файлы или открой папку"),
                    };
                    let title_label = egui::Label::new(
                        RichText::new(title)
                            .font(FontId::proportional(20.0))
                            .strong()
                            .color(pal.text),
                    )
                    .truncate();
                    ui.add(title_label);
                    ui.add_space(2.0);
                    let artist_label = egui::Label::new(
                        RichText::new(artist)
                            .font(FontId::proportional(14.0))
                            .color(pal.text_2),
                    )
                    .truncate();
                    ui.add(artist_label);
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if st.track.is_some() {
                        let (kind, col) = if st.favorite {
                            (IconKind::HeartFilled, pal.accent)
                        } else {
                            (IconKind::Heart, pal.icon_dim)
                        };
                        if icon_button(
                            ui,
                            kind,
                            34.0,
                            18.0,
                            col,
                            pal.pill_on,
                            "В избранное",
                        )
                        .clicked()
                        {
                            act.toggle_favorite = true;
                        }
                    } else if icon_button(
                        ui,
                        IconKind::FolderPlus,
                        34.0,
                        18.0,
                        pal.accent,
                        pal.pill_on,
                        "Добавить папку с музыкой",
                    )
                    .clicked()
                    {
                        act.add_folder = true;
                    }
                });
            },
        );

        // Optional audio format / speed / EQ badges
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
                ui.add_space(2.0);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    for b in badges {
                        let f = FontId::proportional(10.5);
                        let g = ui.painter().layout_no_wrap(b.clone(), f.clone(), pal.text_2);
                        let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 18.0), egui::Sense::hover());
                        ui.painter()
                            .rect_filled(r, CornerRadius::same(9), with_alpha(pal.text, 0.07));
                        ui.painter()
                            .text(r.center(), egui::Align2::CENTER_CENTER, b, f, pal.text_2);
                        ui.add_space(4.0);
                    }
                });
            }
        }

        ui.add_space(12.0);

        // Progress bar (or real waveform for SoundCloud / waveform mode)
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
                ui,
                content_w,
                if st.skin == SkinStyle::SoundCloud {
                    58.0
                } else {
                    44.0
                },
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
                        .font(FontId::monospace(11.0))
                        .color(pal.text_2),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format_time(dur))
                            .font(FontId::monospace(11.0))
                            .color(pal.text_2),
                    );
                });
            },
        );

        ui.add_space(12.0);

        // Main transport controls (Shuffle / Prev / Play-Pause / Next / Repeat)
        ui.allocate_ui_with_layout(
            vec2(content_w, 64.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                let side_gap = ((content_w - 60.0 - 40.0 * 2.0 - 34.0 * 2.0) / 4.0).max(4.0);

                // Shuffle
                let shuf_col = if st.shuffle { pal.accent } else { pal.icon_dim };
                let shuf_resp = icon_button(
                    ui,
                    IconKind::Shuffle,
                    34.0,
                    17.0,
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
                    40.0,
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

                if play_circle_button(ui, st.playing, 60.0, pal.play_bg, pal.play_icon)
                    .on_hover_text("Пауза / Воспр. (Space)")
                    .clicked()
                {
                    act.toggle_play = true;
                }

                ui.add_space(side_gap);

                if icon_button(
                    ui,
                    IconKind::Next,
                    40.0,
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
                    34.0,
                    17.0,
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

        ui.add_space(12.0);

        // Bottom row: Volume slider + quick drawer tab buttons
        ui.allocate_ui_with_layout(
            vec2(content_w, 30.0),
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
                    15.0,
                    pal.icon_dim,
                    pal.pill_on,
                    "Без звука (M)",
                )
                .clicked()
                {
                    act.toggle_mute = true;
                }
                if let Some(v) = volume_slider(
                    ui,
                    (content_w * 0.34).clamp(76.0, 128.0),
                    if st.muted { 0.0 } else { st.volume },
                    pal,
                ) {
                    act.set_volume = Some(v);
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let tabs = [
                        (DrawerTab::Settings, IconKind::Sliders, "Звук, EQ и скины"),
                        (DrawerTab::Lyrics, IconKind::Lyrics, "Текст песни (L)"),
                        (DrawerTab::Queue, IconKind::Queue, "Очередь (Q)"),
                        (DrawerTab::Playlists, IconKind::Playlist, "Плейлисты"),
                        (DrawerTab::Library, IconKind::Library, "Медиатека"),
                    ];
                    for (tab, kind, tip) in tabs {
                        let active = st.drawer_open && st.active_tab == tab;
                        let col = if active { pal.accent } else { pal.icon_dim };
                        if icon_button(ui, kind, 28.0, 15.0, col, pal.pill_on, tip).clicked() {
                            act.open_tab = Some(tab);
                        }
                    }
                });
            },
        );
    });

    act
}
