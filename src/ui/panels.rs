use crate::model::{
    AppConfig, AppView, EQ_LABELS, EQ_PRESETS, SkinStyle, SortOrder, Track, TrackLyrics,
    YandexTheme, format_time,
};
use crate::soundcloud::ScTrack;
use crate::theme::{SkinPalette, mix, with_alpha};
use crate::ui::widgets::{
    IconKind, draw_cover, draw_icon, eq_fader, font_bold, font_med, font_mono, font_reg,
    icon_button, pill_button, play_circle_button, styled_slider, toggle_row, toggle_row_desc,
};
use egui::{
    Align, Align2, CornerRadius, Layout, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextFormat, TextureHandle, Ui, pos2, text::LayoutJob, vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchSource {
    #[default]
    Auto,
    SoundCloud,
    Hitmo,
    Local,
}

pub struct PanelState<'a> {
    pub view: AppView,
    pub cfg: &'a mut AppConfig,
    pub library: &'a [Track],
    pub filtered_indices: &'a [usize],
    pub queue: &'a [PathBuf],
    pub current_track: Option<&'a Track>,
    pub current_path: Option<&'a Path>,
    pub cover: Option<&'a TextureHandle>,
    pub playing: bool,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub lyrics: &'a TrackLyrics,
    pub lyrics_loading: bool,
    pub search_source: &'a mut SearchSource,
    pub search_query: &'a mut String,
    pub focus_search: bool,
    pub sc_results: &'a [ScTrack],
    pub sc_thumbs: &'a HashMap<u64, TextureHandle>,
    pub sc_searching: bool,
    pub sc_loading_id: Option<u64>,
    pub sc_error: Option<&'a str>,
    pub only_favorites: &'a mut bool,
    pub sort_order: &'a mut SortOrder,
    pub scanning: bool,
    pub new_playlist_name: &'a mut String,
    pub selected_playlist: &'a mut Option<usize>,
    pub lyrics_auto_scroll: bool,
    pub update_available: Option<&'a crate::updater::UpdateInfo>,
    pub update_checking: bool,
    pub update_installing: bool,
    pub update_status: Option<&'a str>,
    pub vk_token_input: &'a mut String,
    pub vk_cache: &'a crate::vk::VkCache,
    pub vk_syncing: bool,
    pub vk_error: Option<&'a str>,
    pub vk_resolving_key: Option<&'a str>,
    pub vk_tab_active: &'a mut bool,
    pub vk_playlist_idx: &'a mut Option<usize>,
    pub ym_token_input: &'a mut String,
    pub ym_cache: &'a crate::yandex::YmCache,
    pub ym_syncing: bool,
    pub ym_wave_loading: bool,
    pub ym_error: Option<&'a str>,
    pub ym_resolving_key: Option<&'a str>,
    pub ym_tab_active: &'a mut bool,
    /// `None` = Моя волна, `Some(0)` = Мне нравится, `Some(i + 1)` = playlist[i]
    pub ym_section: &'a mut Option<usize>,
    pub ym_wave_active: bool,
    pub ym_wave_idx: Option<usize>,
    pub ytm_token_input: &'a mut String,
    pub ytm_cache: &'a crate::ytm::YtmCache,
    pub ytm_syncing: bool,
    pub ytm_error: Option<&'a str>,
    pub ytm_resolving_key: Option<&'a str>,
    pub ytm_tab_active: &'a mut bool,
    pub ytm_playlist_idx: &'a mut Option<usize>,
}

#[derive(Default)]
pub struct PanelActions {
    pub back_to_player: bool,
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub play_track: Option<PathBuf>,
    pub sc_search: Option<String>,
    pub sc_play: Option<ScTrack>,
    pub play_from_queue: Option<usize>,
    pub remove_from_queue: Option<usize>,
    pub move_queue_up: Option<usize>,
    pub move_queue_down: Option<usize>,
    pub clear_queue: bool,
    pub enqueue_track: Option<PathBuf>,
    pub toggle_favorite: Option<PathBuf>,
    pub add_folder: bool,
    pub add_files: bool,
    pub rescan: bool,
    pub remove_folder: Option<usize>,
    pub seek_sec: Option<f64>,
    pub eq_changed: bool,
    pub speed_changed: bool,
    pub volume_changed: bool,
    pub config_changed: bool,
    pub play_favorites: bool,
    pub play_playlist: Option<usize>,
    pub create_playlist: Option<String>,
    pub delete_playlist: Option<usize>,
    pub add_current_to_playlist: Option<usize>,
    pub remove_from_playlist: Option<(usize, usize)>,
    pub check_update: bool,
    pub install_update: bool,
    pub vk_connect: Option<String>,
    pub vk_sync: bool,
    pub vk_logout: bool,
    pub vk_play: Option<crate::vk::VkTrack>,
    pub ym_connect: Option<String>,
    pub ym_sync: bool,
    pub ym_logout: bool,
    pub ym_wave_start: bool,
    pub ym_play: Option<(crate::yandex::YmTrack, bool)>,
    pub ym_toggle_like: Option<crate::yandex::YmTrack>,
    pub ytm_connect: Option<String>,
    pub ytm_sync: bool,
    pub ytm_logout: bool,
    pub ytm_play: Option<crate::ytm::YtmTrack>,
    pub open_settings: bool,
}

pub fn render_subview(ui: &mut Ui, pal: &SkinPalette, st: &mut PanelState<'_>) -> PanelActions {
    let mut act = PanelActions::default();
    if st.view == AppView::Lyrics {
        render_lyrics_fullscreen(ui, pal, st, &mut act);
        return act;
    }
    let full = ui.max_rect();
    let col_w = (full.width() - 32.0).clamp(280.0, 620.0);
    let col_left = full.center().x - col_w * 0.5;

    let mini_h = if st.current_track.is_some() { 64.0 } else { 0.0 };
    let header_h = 54.0;

    // Header: Back arrow + screen title
    let header_rect = egui::Rect::from_min_size(pos2(col_left, full.top() + 8.0), vec2(col_w, header_h));
    let mut h_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(header_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    if icon_button(
        &mut h_ui,
        IconKind::Back,
        34.0,
        18.0,
        pal.icon,
        pal.pill_on,
        "Назад к плееру (Esc)",
    )
    .clicked()
    {
        act.back_to_player = true;
    }
    h_ui.add_space(6.0);
    h_ui.label(
        RichText::new(st.view.title())
            .font(font_bold(17.5))
            .color(pal.text),
    );
    if st.view == AppView::Search {
        h_ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = if st.scanning {
                "Сканирую...".to_string()
            } else {
                format!("{} тр.", st.filtered_indices.len())
            };
            ui.label(RichText::new(text).font(font_mono(11.5)).color(pal.text_2));
        });
    }

    // Main content area
    let body_rect = egui::Rect::from_min_max(
        pos2(col_left, header_rect.bottom() + 4.0),
        pos2(col_left + col_w, full.bottom() - mini_h - if mini_h > 0.0 { 12.0 } else { 14.0 }),
    );
    let mut b_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    b_ui.set_clip_rect(body_rect);
    match st.view {
        AppView::Player | AppView::Lyrics => {}
        AppView::Search => render_search(&mut b_ui, pal, st, &mut act),
        AppView::Queue => render_queue(&mut b_ui, pal, st, &mut act),
        AppView::Playlists => render_playlists(&mut b_ui, pal, st, &mut act),
        AppView::Settings => render_settings(&mut b_ui, pal, st, &mut act),
    }

    // Pinned mini-player bar at bottom of sub-views
    if let Some(track) = st.current_track {
        let mini_rect = egui::Rect::from_min_size(
            pos2(col_left, full.bottom() - mini_h - 8.0),
            vec2(col_w, 56.0),
        );
        ui.painter()
            .rect_filled(mini_rect, CornerRadius::same(16), pal.surface);
        ui.painter().rect_stroke(
            mini_rect,
            CornerRadius::same(16),
            Stroke::new(1.0, pal.stroke),
            StrokeKind::Inside,
        );

        // Hairline progress bar across top of mini-player
        let dur = if st.duration_sec > 0.0 {
            st.duration_sec
        } else {
            track.duration_sec as f64
        };
        if dur > 0.0 {
            let frac = (st.position_sec / dur).clamp(0.0, 1.0) as f32;
            let bar_l = mini_rect.left() + 14.0;
            let bar_r = mini_rect.right() - 14.0;
            let bar_w = (bar_r - bar_l).max(1.0);
            ui.painter().rect_filled(
                egui::Rect::from_min_size(pos2(bar_l, mini_rect.top() + 1.0), vec2(bar_w * frac, 2.0)),
                CornerRadius::same(1),
                pal.accent,
            );
        }

        // Clickable body returns to main player
        let click_rect = egui::Rect::from_min_max(
            mini_rect.left_top(),
            pos2(mini_rect.right() - 80.0, mini_rect.bottom()),
        );
        let click_resp = ui.interact(click_rect, ui.id().with("mini_open"), Sense::click());
        if click_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if click_resp.on_hover_text("Открыть плеер").clicked() {
            act.back_to_player = true;
        }

        let cov_rect = egui::Rect::from_min_size(
            pos2(mini_rect.left() + 10.0, mini_rect.center().y - 19.0),
            vec2(38.0, 38.0),
        );
        let mut cov_ui = ui.new_child(egui::UiBuilder::new().max_rect(cov_rect));
        draw_cover(&mut cov_ui, 38.0, 8, st.cover, pal, 0.0, None);

        ui.painter().text(
            pos2(cov_rect.right() + 12.0, mini_rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            truncate_str(track.display_title(), 34),
            font_med(13.0),
            pal.text,
        );
        ui.painter().text(
            pos2(cov_rect.right() + 12.0, mini_rect.center().y + 9.0),
            Align2::LEFT_CENTER,
            truncate_str(track.display_artist(), 36),
            font_reg(11.5),
            pal.text_2,
        );

        let btn_rect = egui::Rect::from_min_max(
            pos2(mini_rect.right() - 78.0, mini_rect.top()),
            pos2(mini_rect.right() - 8.0, mini_rect.bottom()),
        );
        let mut btn_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(btn_rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        if icon_button(&mut btn_ui, IconKind::Next, 30.0, 16.0, pal.icon_dim, pal.pill_on, "Следующий")
            .clicked()
        {
            act.next = true;
        }
        btn_ui.add_space(2.0);
        if icon_button(
            &mut btn_ui,
            if st.playing {
                IconKind::Pause
            } else {
                IconKind::Play
            },
            32.0,
            16.0,
            pal.text,
            pal.pill_on,
            "Пауза / Воспр.",
        )
        .clicked()
        {
            act.toggle_play = true;
        }
    }

    act
}

fn styled_text_input(
    ui: &mut Ui,
    text: &mut String,
    hint: &str,
    focus: bool,
    width: f32,
    height: f32,
    leading_search: bool,
    pal: &SkinPalette,
) -> (bool, bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(width.max(80.0), height), Sense::hover());
    ui.painter()
        .rect_filled(rect, CornerRadius::same(13), mix(pal.surface, pal.text, 0.05));
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(13),
        Stroke::new(1.0, pal.stroke),
        StrokeKind::Inside,
    );

    let mut left_pad = 14.0;
    if leading_search {
        draw_icon(
            ui.painter(),
            pos2(rect.left() + 20.0, rect.center().y),
            15.0,
            IconKind::Search,
            pal.text_2,
        );
        left_pad = 38.0;
    }

    let show_clear = !text.is_empty() && leading_search;
    let right_pad = if show_clear { 32.0 } else { 12.0 };
    let inner_rect = egui::Rect::from_min_max(
        pos2(rect.left() + left_pad, rect.top() + 4.0),
        pos2(rect.right() - right_pad, rect.bottom() - 4.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    #[allow(unused_mut)]
    let mut out = egui::TextEdit::singleline(text)
        .frame(false)
        .hint_text(RichText::new(hint).color(pal.text_2).font(font_reg(13.0)))
        .font(font_reg(13.5))
        .text_color(pal.text)
        .desired_width(inner_rect.width())
        .show(&mut child);
    let resp = out.response;
    #[cfg(target_os = "android")]
    if resp.has_focus() {
        let end = egui::text::CCursor::new(text.chars().count());
        out.state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(end)));
        out.state.store(ui.ctx(), resp.id);
    }
    if focus {
        resp.request_focus();
    }
    let submitted = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));

    let mut cleared = false;
    if show_clear {
        let clr_rect = egui::Rect::from_center_size(
            pos2(rect.right() - 17.0, rect.center().y),
            vec2(22.0, 22.0),
        );
        let clr_resp = ui.interact(clr_rect, ui.id().with("search_clr"), Sense::click());
        if clr_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            ui.painter()
                .circle_filled(clr_rect.center(), 10.0, pal.pill_on);
        }
        draw_icon(ui.painter(), clr_rect.center(), 10.0, IconKind::Close, pal.icon_dim);
        if clr_resp.clicked() {
            text.clear();
            cleared = true;
        }
    }
    (cleared, submitted)
}

fn render_search(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    // Source switch: Авто | SoundCloud | Hitmo | Локальные
    let prev_source = *st.search_source;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (src, label) in [
            (SearchSource::Auto, "Авто"),
            (SearchSource::SoundCloud, "SoundCloud"),
            (SearchSource::Hitmo, "Hitmo"),
            (SearchSource::Local, "Локальные"),
        ] {
            if pill_button(ui, label, *st.search_source == src, pal).clicked() {
                *st.search_source = src;
            }
        }
        if *st.search_source == SearchSource::Local {
            ui.add_space(4.0);
            if icon_button(
                ui,
                IconKind::Refresh,
                30.0,
                15.0,
                if st.scanning { pal.accent } else { pal.icon_dim },
                pal.pill_on,
                "Пересканировать",
            )
            .clicked()
            {
                act.rescan = true;
            }
            if pill_button(ui, "+ Папка", false, pal).clicked() {
                act.add_folder = true;
            }
            if pill_button(ui, "+ Файлы", false, pal).clicked() {
                act.add_files = true;
            }
        }
    });

    let switched_online = *st.search_source != prev_source && *st.search_source != SearchSource::Local;
    ui.add_space(10.0);

    // Search bar with honest provider hint
    let avail_w = ui.available_width();
    let is_online = *st.search_source != SearchSource::Local;
    let hint = match *st.search_source {
        SearchSource::Auto => match st.cfg.online_source {
            crate::model::OnlineSource::Hitmo => "Поиск в локалке и Hitmo...",
            crate::model::OnlineSource::SoundCloud => "Поиск в локалке и SoundCloud...",
            crate::model::OnlineSource::Auto => "Поиск везде (локалка, SC, Hitmo)...",
        },
        SearchSource::SoundCloud => "Поиск треков в SoundCloud...",
        SearchSource::Hitmo => "Поиск треков в Hitmo...",
        SearchSource::Local => "Поиск по локальной медиатеке...",
    };
    let mut trigger_online = switched_online;
    if is_online {
        ui.horizontal(|ui| {
            let input_w = (avail_w - 86.0).max(140.0);
            let (_, submitted) = styled_text_input(
                ui,
                st.search_query,
                hint,
                st.focus_search,
                input_w,
                40.0,
                true,
                pal,
            );
            if submitted || pill_button(ui, "Найти", true, pal).clicked() {
                trigger_online = true;
            }
        });
    } else {
        styled_text_input(
            ui,
            st.search_query,
            hint,
            st.focus_search,
            avail_w,
            40.0,
            true,
            pal,
        );
    }
    if trigger_online && !st.search_query.trim().is_empty() {
        act.sc_search = Some(st.search_query.trim().to_string());
    }

    ui.add_space(10.0);

    if is_online {
        render_soundcloud_results(ui, pal, st, act);
        return;
    }

    // Local library filters + sort
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if pill_button(ui, "Все", !*st.only_favorites, pal).clicked() {
            *st.only_favorites = false;
        }
        if pill_button(ui, "Избранное", *st.only_favorites, pal).clicked() {
            *st.only_favorites = true;
        }
    });

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for order in SortOrder::ALL {
            let active = *st.sort_order == order;
            let f = font_med(11.0);
            let g = ui.painter().layout_no_wrap(order.label().to_string(), f.clone(), pal.text);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 14.0, 22.0), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if active {
                ui.painter()
                    .rect_filled(r, CornerRadius::same(11), mix(pal.surface, pal.accent, 0.18));
            } else if resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(11), pal.pill);
            }
            ui.painter().text(
                r.center(),
                Align2::CENTER_CENTER,
                order.label(),
                f,
                if active { pal.accent } else { pal.text_2 },
            );
            if resp.clicked() {
                *st.sort_order = order;
            }
        }
    });

    ui.add_space(10.0);

    if st.filtered_indices.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            let msg = if st.library.is_empty() {
                "Локальная медиатека пуста"
            } else {
                "Ничего не найдено"
            };
            ui.label(RichText::new(msg).font(font_bold(16.0)).color(pal.text));
            ui.add_space(6.0);
            let sub = if st.library.is_empty() {
                "Добавь папку или перетащи MP3 / FLAC / OGG прямо сюда"
            } else {
                "Попробуй другой запрос"
            };
            ui.label(RichText::new(sub).font(font_reg(12.5)).color(pal.text_2));
            if st.library.is_empty() {
                ui.add_space(16.0);
                if pill_button(ui, "Выбрать папку", true, pal).clicked() {
                    act.add_folder = true;
                }
            }
        });
        return;
    }

    let row_h = 54.0;
    let total_rows = st.filtered_indices.len();
    ScrollArea::vertical()
        .id_salt("search_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, total_rows, |ui, range| {
            for row_idx in range {
                let Some(&lib_idx) = st.filtered_indices.get(row_idx) else {
                    continue;
                };
                let Some(track) = st.library.get(lib_idx) else {
                    continue;
                };
                let is_cur = st.current_path == Some(track.path.as_path());
                let is_fav = st.cfg.favorites.contains(&track.path);

                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_h - 4.0), Sense::click());
                let hovered = resp.hovered();
                let hov_t = ui
                    .ctx()
                    .animate_bool_responsive(resp.id.with("rh"), hovered);
                if hovered {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let bg = if is_cur {
                    mix(pal.bg, pal.accent, 0.14)
                } else {
                    mix(pal.bg, pal.text, 0.055 * hov_t)
                };
                ui.painter().rect_filled(rect, CornerRadius::same(12), bg);

                let inner = rect.shrink2(vec2(14.0, 6.0));
                ui.painter().text(
                    pos2(inner.left(), inner.top() + 10.0),
                    Align2::LEFT_CENTER,
                    truncate_str(track.display_title(), 42),
                    font_med(13.5),
                    if is_cur { pal.accent } else { pal.text },
                );
                let sub = if track.album.is_empty() {
                    track.display_artist().to_string()
                } else {
                    format!("{} · {}", track.display_artist(), track.album)
                };
                ui.painter().text(
                    pos2(inner.left(), inner.top() + 28.0),
                    Align2::LEFT_CENTER,
                    truncate_str(&sub, 46),
                    font_reg(11.5),
                    pal.text_2,
                );

                ui.painter().text(
                    pos2(inner.right() - 54.0, inner.center().y),
                    Align2::RIGHT_CENTER,
                    format_time(track.duration_sec as f64),
                    font_mono(11.0),
                    pal.text_2,
                );

                let fav_rect = egui::Rect::from_center_size(
                    pos2(inner.right() - 30.0, inner.center().y),
                    vec2(24.0, 24.0),
                );
                let fav_resp = ui.interact(
                    fav_rect,
                    ui.id().with(("lib_fav", row_idx)),
                    Sense::click(),
                );
                if hovered || is_fav {
                    draw_icon(
                        ui.painter(),
                        fav_rect.center(),
                        14.0,
                        if is_fav {
                            IconKind::HeartFilled
                        } else {
                            IconKind::Heart
                        },
                        if is_fav { pal.accent } else { pal.icon_dim },
                    );
                }
                if fav_resp.clicked() {
                    act.toggle_favorite = Some(track.path.clone());
                }

                let add_rect = egui::Rect::from_center_size(
                    pos2(inner.right() - 6.0, inner.center().y),
                    vec2(24.0, 24.0),
                );
                let add_resp = ui.interact(
                    add_rect,
                    ui.id().with(("lib_add", row_idx)),
                    Sense::click(),
                );
                if hovered {
                    draw_icon(ui.painter(), add_rect.center(), 14.0, IconKind::Plus, pal.icon_dim);
                }
                let add_clicked = add_resp.on_hover_text("В очередь").clicked();
                if add_clicked {
                    act.enqueue_track = Some(track.path.clone());
                }
                if resp.clicked() && !fav_resp.clicked() && !add_clicked {
                    act.play_track = Some(track.path.clone());
                }
                ui.add_space(4.0);
            }
        });
}

fn render_soundcloud_results(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &PanelState<'_>,
    act: &mut PanelActions,
) {
    let provider_name = match *st.search_source {
        SearchSource::Hitmo => "Hitmo",
        SearchSource::SoundCloud => "SoundCloud",
        SearchSource::Auto => match st.cfg.online_source {
            crate::model::OnlineSource::Hitmo => "Hitmo",
            crate::model::OnlineSource::SoundCloud => "SoundCloud",
            crate::model::OnlineSource::Auto => "SoundCloud / Hitmo",
        },
        SearchSource::Local => "Медиатека",
    };

    let show_local_matches = *st.search_source == SearchSource::Auto
        && !st.search_query.trim().is_empty()
        && !st.filtered_indices.is_empty();

    if st.sc_searching && !show_local_matches {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(
                RichText::new(format!("Ищу в {provider_name}..."))
                    .font(font_med(14.5))
                    .color(pal.text_2),
            );
        });
        return;
    }

    if let Some(err) = st.sc_error
        && !show_local_matches
    {
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            ui.label(RichText::new(err).font(font_reg(13.0)).color(pal.text_2));
        });
        return;
    }

    if st.sc_results.is_empty() && !show_local_matches {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(
                RichText::new(format!("Поиск по {provider_name}"))
                    .font(font_bold(16.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Введи название трека или исполнителя.\nРаботает без API-ключа.")
                    .font(font_reg(12.5))
                    .color(pal.text_2),
            );
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("sc_results_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if show_local_matches {
                ui.label(
                    RichText::new("Локальные")
                        .font(font_med(11.5))
                        .color(pal.text_2),
                );
                ui.add_space(4.0);
                for &lib_idx in st.filtered_indices.iter().take(5) {
                    let Some(track) = st.library.get(lib_idx) else {
                        continue;
                    };
                    let is_cur = st.current_path == Some(track.path.as_path());
                    let (rect, resp) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                    let hov_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("alh"), resp.hovered());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    let bg = if is_cur {
                        mix(pal.bg, pal.accent, 0.14)
                    } else {
                        mix(pal.bg, pal.text, 0.055 * hov_t)
                    };
                    ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
                    let max_w = (rect.width() - 72.0).max(80.0);
                    crate::ui::widgets::paint_text_ellipsis(
                        ui.painter(),
                        pos2(rect.left() + 12.0, rect.top() + 16.0),
                        Align2::LEFT_CENTER,
                        track.display_title(),
                        font_med(13.0),
                        if is_cur { pal.accent } else { pal.text },
                        max_w,
                    );
                    crate::ui::widgets::paint_text_ellipsis(
                        ui.painter(),
                        pos2(rect.left() + 12.0, rect.top() + 33.0),
                        Align2::LEFT_CENTER,
                        track.display_artist(),
                        font_reg(11.5),
                        pal.text_2,
                        max_w,
                    );
                    ui.painter().text(
                        pos2(rect.right() - 12.0, rect.center().y),
                        Align2::RIGHT_CENTER,
                        format_time(track.duration_sec as f64),
                        font_mono(11.0),
                        pal.text_2,
                    );
                    if resp.clicked() {
                        act.play_track = Some(track.path.clone());
                    }
                    ui.add_space(4.0);
                }
                ui.add_space(8.0);
                if st.sc_searching {
                    ui.label(
                        RichText::new(format!("Ищу в {provider_name}..."))
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                    );
                } else if !st.sc_results.is_empty() {
                    let online_hdr = if st.sc_results.first().map(|t| t.is_hitmo).unwrap_or(false) {
                        "Hitmo"
                    } else {
                        "SoundCloud"
                    };
                    ui.label(
                        RichText::new(online_hdr)
                            .font(font_med(11.5))
                            .color(pal.text_2),
                    );
                    ui.add_space(4.0);
                }
            }

            for sc in st.sc_results {
                let is_loading = st.sc_loading_id == Some(sc.id);
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
                let hov_t = ui
                    .ctx()
                    .animate_bool_responsive(resp.id.with("sch"), resp.hovered());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let bg = if is_loading {
                    mix(pal.bg, pal.accent, 0.16)
                } else {
                    mix(pal.bg, pal.text, 0.055 * hov_t)
                };
                ui.painter().rect_filled(rect, CornerRadius::same(12), bg);

                let thumb_rect = egui::Rect::from_min_size(
                    pos2(rect.left() + 8.0, rect.center().y - 21.0),
                    vec2(42.0, 42.0),
                );
                if let Some(tex) = st.sc_thumbs.get(&sc.id) {
                    egui::Image::from_texture((tex.id(), thumb_rect.size()))
                        .corner_radius(CornerRadius::same(8))
                        .paint_at(ui, thumb_rect);
                } else {
                    ui.painter()
                        .rect_filled(thumb_rect, CornerRadius::same(8), pal.placeholder);
                    draw_icon(
                        ui.painter(),
                        thumb_rect.center(),
                        16.0,
                        IconKind::Play,
                        pal.placeholder_icon,
                    );
                }

                let text_l = thumb_rect.right() + 12.0;
                let max_chars = ((rect.right() - 72.0 - text_l) / 7.8).max(16.0) as usize;
                ui.painter().text(
                    pos2(text_l, rect.center().y - 9.0),
                    Align2::LEFT_CENTER,
                    truncate_str(&sc.title, max_chars),
                    font_med(13.5),
                    if is_loading { pal.accent } else { pal.text },
                );
                ui.painter().text(
                    pos2(text_l, rect.center().y + 10.0),
                    Align2::LEFT_CENTER,
                    truncate_str(&sc.artist, max_chars + 4),
                    font_reg(11.5),
                    pal.text_2,
                );

                let right_label = if is_loading {
                    "Загрузка...".to_string()
                } else {
                    format_time(sc.duration_sec as f64)
                };
                ui.painter().text(
                    pos2(rect.right() - 12.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    right_label,
                    font_mono(11.0),
                    if is_loading { pal.accent } else { pal.text_2 },
                );

                if resp.clicked() && !is_loading {
                    act.sc_play = Some(sc.clone());
                }
                ui.add_space(4.0);
            }
        });
}

fn render_queue(ui: &mut Ui, pal: &SkinPalette, st: &PanelState<'_>, act: &mut PanelActions) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Треков: {}", st.queue.len()))
                .font(font_med(12.5))
                .color(pal.text_2),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !st.queue.is_empty() && pill_button(ui, "Очистить", false, pal).clicked() {
                act.clear_queue = true;
            }
        });
    });
    ui.add_space(10.0);

    if st.queue.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(RichText::new("Очередь пуста").font(font_bold(15.5)).color(pal.text));
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("queue_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for (idx, path) in st.queue.iter().enumerate() {
                let track = st.library.iter().find(|t| &t.path == path);
                let title = track
                    .map(|t| t.display_title().to_string())
                    .unwrap_or_else(|| {
                        path.file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Unknown")
                            .to_string()
                    });
                let artist = track.map(|t| t.display_artist()).unwrap_or("");
                let is_cur = st.current_path == Some(path.as_path());

                ui.horizontal(|ui| {
                    let row_w = (ui.available_width() - 80.0).max(120.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 46.0), Sense::click());
                    let hov_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("qh"), resp.hovered());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(11),
                        if is_cur {
                            mix(pal.bg, pal.accent, 0.14)
                        } else {
                            mix(pal.bg, pal.text, 0.055 * hov_t)
                        },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 15.0),
                        Align2::LEFT_CENTER,
                        truncate_str(&title, 36),
                        font_med(13.0),
                        if is_cur { pal.accent } else { pal.text },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 32.0),
                        Align2::LEFT_CENTER,
                        truncate_str(artist, 38),
                        font_reg(11.5),
                        pal.text_2,
                    );
                    if resp.clicked() {
                        act.play_from_queue = Some(idx);
                    }
                    if icon_button(ui, IconKind::ChevronUp, 24.0, 12.0, pal.icon_dim, pal.pill_on, "Выше")
                        .clicked()
                    {
                        act.move_queue_up = Some(idx);
                    }
                    if icon_button(ui, IconKind::ChevronDown, 24.0, 12.0, pal.icon_dim, pal.pill_on, "Ниже")
                        .clicked()
                    {
                        act.move_queue_down = Some(idx);
                    }
                    if icon_button(ui, IconKind::Trash, 24.0, 12.0, pal.icon_dim, pal.pill_on, "Убрать")
                        .clicked()
                    {
                        act.remove_from_queue = Some(idx);
                    }
                });
                ui.add_space(3.0);
            }
        });
}

fn render_playlists(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 98.0).max(120.0);
        let (_, submit) = styled_text_input(
            ui,
            st.new_playlist_name,
            "Новый плейлист...",
            false,
            w,
            36.0,
            false,
            pal,
        );
        if (pill_button(ui, "Создать", false, pal).clicked() || submit)
            && !st.new_playlist_name.trim().is_empty()
        {
            act.create_playlist = Some(st.new_playlist_name.trim().to_string());
            st.new_playlist_name.clear();
        }
    });
    ui.add_space(10.0);

    // Pinned "Избранное" + "VK" + "Яндекс" + "YT Music" + custom playlists
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let fav_label = format!("Избранное · {}", st.cfg.favorites.len());
        if pill_button(
            ui,
            &fav_label,
            !*st.vk_tab_active
                && !*st.ym_tab_active
                && !*st.ytm_tab_active
                && st.selected_playlist.is_none(),
            pal,
        )
        .clicked()
        {
            *st.vk_tab_active = false;
            *st.ym_tab_active = false;
            *st.ytm_tab_active = false;
            *st.selected_playlist = None;
        }
        let vk_label = if st.cfg.vk_token.is_some() {
            format!("VK · {}", st.vk_cache.tracks.len())
        } else {
            "VK".to_string()
        };
        if pill_button(ui, &vk_label, *st.vk_tab_active, pal).clicked() {
            *st.vk_tab_active = true;
            *st.ym_tab_active = false;
            *st.ytm_tab_active = false;
            *st.selected_playlist = None;
        }
        let ym_label = if st.cfg.yandex_token.is_some() {
            format!("Яндекс · {}", st.ym_cache.likes.len())
        } else {
            "Яндекс".to_string()
        };
        if pill_button(ui, &ym_label, *st.ym_tab_active, pal).clicked() {
            *st.ym_tab_active = true;
            *st.vk_tab_active = false;
            *st.ytm_tab_active = false;
            *st.selected_playlist = None;
        }
        let ytm_label = if st.cfg.ytm_token.is_some() {
            format!("YT Music · {}", st.ytm_cache.likes.len())
        } else {
            "YT Music".to_string()
        };
        if pill_button(ui, &ytm_label, *st.ytm_tab_active, pal).clicked() {
            *st.ytm_tab_active = true;
            *st.vk_tab_active = false;
            *st.ym_tab_active = false;
            *st.selected_playlist = None;
        }
        for (idx, pl) in st.cfg.playlists.iter().enumerate() {
            let active = !*st.vk_tab_active
                && !*st.ym_tab_active
                && !*st.ytm_tab_active
                && *st.selected_playlist == Some(idx);
            let label = format!("{} · {}", pl.name, pl.tracks.len());
            if pill_button(ui, &label, active, pal).clicked() {
                *st.vk_tab_active = false;
                *st.ym_tab_active = false;
                *st.ytm_tab_active = false;
                *st.selected_playlist = Some(idx);
            }
        }
    });

    ui.add_space(12.0);

    if *st.vk_tab_active {
        render_vk_playlists(ui, pal, st, act);
        return;
    }
    if *st.ym_tab_active {
        render_yandex_playlists(ui, pal, st, act);
        return;
    }
    if *st.ytm_tab_active {
        render_ytm_playlists(ui, pal, st, act);
        return;
    }

    // Render Favorites when selected_playlist is None
    if st.selected_playlist.is_none() {
        ui.horizontal(|ui| {
            if !st.cfg.favorites.is_empty() && pill_button(ui, "Играть все", true, pal).clicked() {
                act.play_favorites = true;
            }
        });
        ui.add_space(10.0);
        let favs = st.cfg.favorites.clone();
        ScrollArea::vertical()
            .id_salt("fav_tracks_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if favs.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(44.0);
                        ui.label(
                            RichText::new("В Избранном пока пусто")
                                .font(font_bold(15.0))
                                .color(pal.text),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Нажми «+» или сердечко рядом с треком, и он появится здесь")
                                .font(font_reg(12.5))
                                .color(pal.text_2),
                        );
                    });
                    return;
                }
                for path in favs {
                    let track = st.library.iter().find(|t| t.path == path);
                    let title = track
                        .map(|t| t.display_title().to_string())
                        .unwrap_or_else(|| {
                            path.file_stem()
                                .and_then(|s| s.to_str())
                                .unwrap_or("Unknown")
                                .to_string()
                        });
                    let artist = track.map(|t| t.display_artist()).unwrap_or("");
                    let is_cur = st.current_path == Some(path.as_path());
                    ui.horizontal(|ui| {
                        let row_w = (ui.available_width() - 28.0).max(120.0);
                        let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 46.0), Sense::click());
                        let hov_t = ui
                            .ctx()
                            .animate_bool_responsive(resp.id.with("favh"), resp.hovered());
                        if resp.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        ui.painter().rect_filled(
                            rect,
                            CornerRadius::same(11),
                            if is_cur {
                                mix(pal.bg, pal.accent, 0.14)
                            } else {
                                mix(pal.bg, pal.text, 0.055 * hov_t)
                            },
                        );
                        ui.painter().text(
                            pos2(rect.left() + 12.0, rect.top() + 15.0),
                            Align2::LEFT_CENTER,
                            truncate_str(&title, 38),
                            font_med(13.0),
                            if is_cur { pal.accent } else { pal.text },
                        );
                        ui.painter().text(
                            pos2(rect.left() + 12.0, rect.top() + 32.0),
                            Align2::LEFT_CENTER,
                            truncate_str(artist, 40),
                            font_reg(11.5),
                            pal.text_2,
                        );
                        if resp.clicked() {
                            act.play_track = Some(path.clone());
                        }
                        if icon_button(
                            ui,
                            IconKind::Close,
                            22.0,
                            11.0,
                            pal.icon_dim,
                            pal.pill_on,
                            "Убрать из Избранного",
                        )
                        .clicked()
                        {
                            act.toggle_favorite = Some(path);
                        }
                    });
                    ui.add_space(3.0);
                }
            });
        return;
    }

    let Some(sel_idx) = *st.selected_playlist else {
        return;
    };
    let Some(pl) = st.cfg.playlists.get(sel_idx) else {
        *st.selected_playlist = None;
        return;
    };

    ui.horizontal(|ui| {
        if pill_button(ui, "Играть все", true, pal).clicked() {
            act.play_playlist = Some(sel_idx);
        }
        if st.current_path.is_some() && pill_button(ui, "+ Текущий", false, pal).clicked() {
            act.add_current_to_playlist = Some(sel_idx);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if icon_button(
                ui,
                IconKind::Trash,
                28.0,
                14.0,
                pal.icon_dim,
                pal.pill_on,
                "Удалить плейлист",
            )
            .clicked()
            {
                act.delete_playlist = Some(sel_idx);
            }
        });
    });

    ui.add_space(10.0);
    ScrollArea::vertical()
        .id_salt("playlist_tracks_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if pl.tracks.is_empty() {
                ui.label(RichText::new("Плейлист пуст.").color(pal.text_2));
                return;
            }
            for (t_idx, path) in pl.tracks.iter().enumerate() {
                let track = st.library.iter().find(|t| &t.path == path);
                let title = track
                    .map(|t| t.display_title().to_string())
                    .unwrap_or_else(|| {
                        path.file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Unknown")
                            .to_string()
                    });
                let artist = track.map(|t| t.display_artist()).unwrap_or("");
                let is_cur = st.current_path == Some(path.as_path());
                ui.horizontal(|ui| {
                    let row_w = (ui.available_width() - 28.0).max(120.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 46.0), Sense::click());
                    let hov_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("plh"), resp.hovered());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(11),
                        if is_cur {
                            mix(pal.bg, pal.accent, 0.14)
                        } else {
                            mix(pal.bg, pal.text, 0.055 * hov_t)
                        },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 15.0),
                        Align2::LEFT_CENTER,
                        truncate_str(&title, 38),
                        font_med(13.0),
                        if is_cur { pal.accent } else { pal.text },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 32.0),
                        Align2::LEFT_CENTER,
                        truncate_str(artist, 40),
                        font_reg(11.5),
                        pal.text_2,
                    );
                    if resp.clicked() {
                        act.play_track = Some(path.clone());
                    }
                    if icon_button(ui, IconKind::Close, 22.0, 11.0, pal.icon_dim, pal.pill_on, "Убрать")
                        .clicked()
                    {
                        act.remove_from_playlist = Some((sel_idx, t_idx));
                    }
                });
                ui.add_space(3.0);
            }
        });
}

fn render_lyrics_fullscreen(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &PanelState<'_>,
    act: &mut PanelActions,
) {
    let full = ui.max_rect();
    let wide = full.width() >= 700.0;

    // Close / collapse button in top-right (perfectly centered circle + crisp chevron)
    let close_center = pos2(full.right() - 32.0, full.top() + 30.0);
    let close_rect = egui::Rect::from_center_size(close_center, vec2(38.0, 38.0));
    let cl_resp = ui.interact(close_rect, ui.id().with("lyrics_close_btn"), Sense::click());
    let hov_t = ui
        .ctx()
        .animate_bool_responsive(cl_resp.id.with("hov"), cl_resp.hovered());
    if cl_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = mix(pal.bg, pal.text, 0.09 + 0.08 * hov_t);
    ui.painter().circle_filled(close_center, 18.0, bg);
    let c = close_center;
    let st_line = Stroke::new(2.2, pal.icon);
    let p1 = pos2(c.x - 5.5, c.y - 2.2);
    let p2 = pos2(c.x, c.y + 3.3);
    let p3 = pos2(c.x + 5.5, c.y - 2.2);
    ui.painter().line_segment([p1, p2], st_line);
    ui.painter().line_segment([p2, p3], st_line);
    ui.painter().circle_filled(p1, 1.1, pal.icon);
    ui.painter().circle_filled(p2, 1.1, pal.icon);
    ui.painter().circle_filled(p3, 1.1, pal.icon);
    if cl_resp.on_hover_text("Закрыть текст (Esc)").clicked() {
        act.back_to_player = true;
    }

    let dur = if st.duration_sec > 0.0 {
        st.duration_sec
    } else {
        st.current_track.map(|t| t.duration_sec as f64).unwrap_or(0.0)
    };
    let prog = if dur > 0.0 {
        (st.position_sec / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    let title = st
        .current_track
        .map(|t| t.display_title())
        .unwrap_or("Ничего не играет");
    let artist = st
        .current_track
        .map(|t| t.display_artist())
        .unwrap_or("");

    if wide {
        // Two-column Yandex Music style: Cover + info + mini-transport on the left, karaoke lyrics on the right
        let left_w = (full.width() * 0.40).clamp(260.0, 420.0);
        let left_rect = egui::Rect::from_min_max(
            pos2(full.left() + 28.0, full.top() + 24.0),
            pos2(full.left() + left_w, full.bottom() - 24.0),
        );
        let right_rect = egui::Rect::from_min_max(
            pos2(left_rect.right() + 20.0, full.top() + 28.0),
            pos2(full.right() - 56.0, full.bottom() - 28.0),
        );

        let cover_sz = (left_rect.width() - 36.0)
            .min(left_rect.height() - 170.0)
            .clamp(160.0, 310.0);
        let block_h = cover_sz + 132.0;
        let block_top = (left_rect.center().y - block_h * 0.5).max(left_rect.top() + 12.0);
        let cx = left_rect.center().x;

        // Cover art
        let cover_rect = egui::Rect::from_min_size(
            pos2(cx - cover_sz * 0.5, block_top),
            vec2(cover_sz, cover_sz),
        );
        let mut cov_ui = ui.new_child(egui::UiBuilder::new().max_rect(cover_rect));
        draw_cover(&mut cov_ui, cover_sz, 16, st.cover, pal, 0.0, None);

        // Track title & artist centered under cover
        let title_y = cover_rect.bottom() + 22.0;
        ui.painter().text(
            pos2(cx, title_y),
            Align2::CENTER_CENTER,
            truncate_str(title, 34),
            font_bold(15.5),
            pal.text,
        );
        ui.painter().text(
            pos2(cx, title_y + 20.0),
            Align2::CENTER_CENTER,
            truncate_str(artist, 38),
            font_reg(12.5),
            pal.text_2,
        );

        // Slim interactive progress bar
        let bar_y = title_y + 44.0;
        let bar_rect = egui::Rect::from_center_size(pos2(cx, bar_y), vec2(cover_sz, 16.0));
        let bar_resp = ui.interact(bar_rect, ui.id().with("lyr_seek_wide"), Sense::click_and_drag());
        if bar_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if (bar_resp.clicked() || bar_resp.dragged()) && dur > 0.0 {
            if let Some(pos) = bar_resp.interact_pointer_pos() {
                let f = ((pos.x - bar_rect.left()) / bar_rect.width().max(1.0)).clamp(0.0, 1.0);
                act.seek_sec = Some(f as f64 * dur);
            }
        }
        let track_r = egui::Rect::from_center_size(pos2(cx, bar_y), vec2(cover_sz, 3.5));
        ui.painter()
            .rect_filled(track_r, CornerRadius::same(2), mix(pal.bg, pal.text, 0.16));
        let fill_w = (cover_sz * prog).max(0.0);
        if fill_w > 0.5 {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(track_r.min, vec2(fill_w, 3.5)),
                CornerRadius::same(2),
                pal.text,
            );
        }

        // Compact Prev / Play / Next row
        let ctrl_y = bar_y + 34.0;
        let mut pr_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx - 56.0, ctrl_y), vec2(40.0, 40.0))),
        );
        if icon_button(&mut pr_ui, IconKind::Prev, 36.0, 20.0, pal.icon, pal.pill_on, "Предыдущий").clicked() {
            act.prev = true;
        }
        let mut pl_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx, ctrl_y), vec2(48.0, 48.0))),
        );
        if play_circle_button(&mut pl_ui, st.playing, 44.0, pal.play_bg, pal.play_icon)
            .on_hover_text("Пауза / Воспр.")
            .clicked()
        {
            act.toggle_play = true;
        }
        let mut nx_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx + 56.0, ctrl_y), vec2(40.0, 40.0))),
        );
        if icon_button(&mut nx_ui, IconKind::Next, 36.0, 20.0, pal.icon, pal.pill_on, "Следующий").clicked() {
            act.next = true;
        }

        render_karaoke_lyrics(ui, right_rect, pal, st, act, true);
    } else {
        // Compact narrow layout: header with small cover + title, karaoke lyrics center, mini transport bottom
        let header_rect = egui::Rect::from_min_max(
            pos2(full.left() + 20.0, full.top() + 14.0),
            pos2(full.right() - 62.0, full.top() + 62.0),
        );
        let cov_rect = egui::Rect::from_min_size(pos2(header_rect.left(), header_rect.top() + 2.0), vec2(42.0, 42.0));
        let mut cov_ui = ui.new_child(egui::UiBuilder::new().max_rect(cov_rect));
        draw_cover(&mut cov_ui, 42.0, 8, st.cover, pal, 0.0, None);
        let txt_x = cov_rect.right() + 12.0;
        let txt_w = (header_rect.right() - txt_x - 6.0).max(60.0);
        crate::ui::widgets::paint_text_ellipsis(
            ui.painter(),
            pos2(txt_x, cov_rect.center().y - 9.0),
            Align2::LEFT_CENTER,
            title,
            font_bold(15.0),
            pal.text,
            txt_w,
        );
        crate::ui::widgets::paint_text_ellipsis(
            ui.painter(),
            pos2(txt_x, cov_rect.center().y + 10.0),
            Align2::LEFT_CENTER,
            artist,
            font_reg(12.5),
            pal.text_2,
            txt_w,
        );

        let lyrics_rect = egui::Rect::from_min_max(
            pos2(full.left() + 22.0, header_rect.bottom() + 8.0),
            pos2(full.right() - 22.0, full.bottom() - 96.0),
        );
        render_karaoke_lyrics(ui, lyrics_rect, pal, st, act, false);

        // Bottom slim seekbar + transport
        let bw = (full.width() - 48.0).max(160.0);
        let bar_y = full.bottom() - 78.0;
        let bar_rect = egui::Rect::from_center_size(pos2(full.center().x, bar_y), vec2(bw, 16.0));
        let bar_resp = ui.interact(bar_rect, ui.id().with("lyr_seek_narrow"), Sense::click_and_drag());
        if bar_resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if (bar_resp.clicked() || bar_resp.dragged()) && dur > 0.0 {
            if let Some(pos) = bar_resp.interact_pointer_pos() {
                let f = ((pos.x - bar_rect.left()) / bar_rect.width().max(1.0)).clamp(0.0, 1.0);
                act.seek_sec = Some(f as f64 * dur);
            }
        }
        let track_r = egui::Rect::from_center_size(pos2(full.center().x, bar_y), vec2(bw, 3.5));
        ui.painter()
            .rect_filled(track_r, CornerRadius::same(2), mix(pal.bg, pal.text, 0.16));
        let fill_w = (bw * prog).max(0.0);
        if fill_w > 0.5 {
            ui.painter().rect_filled(
                egui::Rect::from_min_size(track_r.min, vec2(fill_w, 3.5)),
                CornerRadius::same(2),
                pal.text,
            );
        }

        let ctrl_y = full.bottom() - 36.0;
        let cx = full.center().x;
        let mut pr_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx - 60.0, ctrl_y), vec2(40.0, 40.0))),
        );
        if icon_button(&mut pr_ui, IconKind::Prev, 38.0, 22.0, pal.icon, pal.pill_on, "Предыдущий").clicked() {
            act.prev = true;
        }
        let mut pl_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx, ctrl_y), vec2(50.0, 50.0))),
        );
        if play_circle_button(&mut pl_ui, st.playing, 46.0, pal.play_bg, pal.play_icon)
            .on_hover_text("Пауза / Воспр.")
            .clicked()
        {
            act.toggle_play = true;
        }
        let mut nx_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx + 60.0, ctrl_y), vec2(40.0, 40.0))),
        );
        if icon_button(&mut nx_ui, IconKind::Next, 38.0, 22.0, pal.icon, pal.pill_on, "Следующий").clicked() {
            act.next = true;
        }
    }
}

fn render_karaoke_lyrics(
    ui: &mut Ui,
    rect: egui::Rect,
    pal: &SkinPalette,
    st: &PanelState<'_>,
    act: &mut PanelActions,
    centered: bool,
) {
    let mut l_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(if centered { Align::Center } else { Align::Min })),
    );
    l_ui.set_clip_rect(rect);

    if st.lyrics_loading {
        l_ui.vertical_centered(|ui| {
            ui.add_space(rect.height() * 0.38);
            ui.label(
                RichText::new("Ищу текст песни...")
                    .font(font_med(17.0))
                    .color(pal.text_2),
            );
        });
        return;
    }

    if st.lyrics.is_empty() {
        l_ui.vertical_centered(|ui| {
            ui.add_space(rect.height() * 0.35);
            ui.label(
                RichText::new("Текст не найден")
                    .font(font_bold(20.0))
                    .color(pal.text),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Автопоиск по LRCLIB ничего не нашёл.\nМожно положить .lrc или .txt рядом с треком.",
                )
                .font(font_reg(13.5))
                .color(pal.text_2),
            );
        });
        return;
    }

    let pos_ms = st.position_sec.max(0.0) * 1000.0;
    let active_idx = if st.lyrics.synced {
        st.lyrics.index_at(pos_ms as u64)
    } else {
        None
    };

    let active_size = if centered { 27.0 } else { 22.0 };
    let idle_size = if centered { 23.0 } else { 19.5 };
    let dim_col = mix(pal.bg, pal.text, 0.30);
    let hover_col = mix(pal.bg, pal.text, 0.62);
    let v_pad = (rect.height() * 0.28).max(48.0);

    ScrollArea::vertical()
        .id_salt("lyrics_karaoke_scroll")
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(&mut l_ui, |ui| {
            ui.set_width(rect.width());
            ui.add_space(v_pad);

            if st.lyrics.synced {
                for (i, line) in st.lyrics.lines.iter().enumerate() {
                    let is_active = active_idx == Some(i);
                    let text = if line.text.is_empty() {
                        "···"
                    } else {
                        &line.text
                    };

                    let resp = if is_active {
                        // Smooth character/word progressive glow (dim -> bright white)
                        let next_ms = st.lyrics.lines.get(i + 1).map(|l| l.time_ms);
                        let chars: Vec<char> = text.chars().collect();
                        let total = chars.len().max(1) as f64;
                        let est_ms = (total * 95.0).clamp(1800.0, 9000.0);
                        let span_ms = match next_ms {
                            Some(n) if n > line.time_ms => {
                                ((n - line.time_ms) as f64).min(est_ms * 1.35).max(700.0)
                            }
                            _ => est_ms,
                        };
                        let progress = ((pos_ms - line.time_ms as f64) / span_ms).clamp(0.0, 1.0) as f32;
                        let edge = 0.14_f32;
                        let font = font_bold(active_size);

                        let mut job = LayoutJob::default();
                        job.wrap.max_width = rect.width() - 8.0;
                        if centered {
                            job.halign = Align::Center;
                        }
                        let mut buf = [0u8; 4];
                        for (ci, ch) in chars.iter().enumerate() {
                            let frac = ci as f32 / total as f32;
                            let lit = ((progress * (1.0 + edge) - frac) / edge).clamp(0.0, 1.0);
                            let col = mix(dim_col, pal.text, lit);
                            let s = ch.encode_utf8(&mut buf);
                            job.append(
                                s,
                                0.0,
                                TextFormat {
                                    font_id: font.clone(),
                                    color: col,
                                    ..Default::default()
                                },
                            );
                        }
                        ui.add(egui::Label::new(job).wrap().sense(Sense::click()))
                    } else {
                        let id = ui.id().with(("lyr_line", i));
                        let was_hov = ui.ctx().data(|d| d.get_temp::<bool>(id).unwrap_or(false));
                        let dist = active_idx
                            .map(|a| i.abs_diff(a))
                            .unwrap_or(1);
                        let alpha = match dist {
                            1 => 0.36,
                            2 => 0.22,
                            3 => 0.13,
                            _ => 0.07,
                        };
                        let col = if was_hov {
                            hover_col
                        } else {
                            with_alpha(pal.text, alpha)
                        };
                        let mut job = LayoutJob::default();
                        job.wrap.max_width = rect.width() - 8.0;
                        if centered {
                            job.halign = Align::Center;
                        }
                        job.append(
                            text,
                            0.0,
                            TextFormat {
                                font_id: font_bold(idle_size),
                                color: col,
                                ..Default::default()
                            },
                        );
                        let r = ui.add(egui::Label::new(job).wrap().sense(Sense::click()));
                        ui.ctx().data_mut(|d| d.insert_temp(id, r.hovered()));
                        r
                    };

                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        act.seek_sec = Some(line.time_ms as f64 / 1000.0);
                    }
                    if is_active && st.lyrics_auto_scroll {
                        resp.scroll_to_me(Some(Align::Center));
                    }
                    ui.add_space(if centered { 20.0 } else { 16.0 });
                }
            } else {
                let mut job = LayoutJob::default();
                job.wrap.max_width = rect.width() - 8.0;
                if centered {
                    job.halign = Align::Center;
                }
                job.append(
                    &st.lyrics.plain,
                    0.0,
                    TextFormat {
                        font_id: font_med(18.0),
                        color: pal.text,
                        ..Default::default()
                    },
                );
                ui.add(egui::Label::new(job).wrap());
            }

            ui.add_space(v_pad);
        });
}

fn render_vk_playlists(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    if st.cfg.vk_token.is_none() {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(
                RichText::new("VK Музыка не подключена")
                    .font(font_bold(16.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Подключи аккаунт в Настройках — треки и аудио пойдут напрямую из VK\n(с фоллбэком на SoundCloud / Hitmo, если трек зашифрован).",
                )
                .font(font_reg(12.5))
                .color(pal.text_2),
            );
            ui.add_space(14.0);
            if pill_button(ui, "Открыть Настройки", true, pal).clicked() {
                act.open_settings = true;
            }
        });
        return;
    }

    // Sub-header: account + Sync button + VK playlist selector
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let sync_lbl = if st.vk_syncing {
            "Синхр..."
        } else {
            "Обновить из VK"
        };
        if pill_button(ui, sync_lbl, false, pal).clicked() && !st.vk_syncing {
            act.vk_sync = true;
        }
        let my_lbl = format!("Моя музыка · {}", st.vk_cache.tracks.len());
        if pill_button(ui, &my_lbl, st.vk_playlist_idx.is_none(), pal).clicked() {
            *st.vk_playlist_idx = None;
        }
        for (i, pl) in st.vk_cache.playlists.iter().enumerate() {
            let lbl = format!("{} · {}", truncate_str(&pl.title, 20), pl.count);
            if pill_button(ui, &lbl, *st.vk_playlist_idx == Some(i), pal).clicked() {
                *st.vk_playlist_idx = Some(i);
            }
        }
    });

    if let Some(err) = st.vk_error {
        ui.add_space(6.0);
        ui.label(RichText::new(err).font(font_reg(12.0)).color(pal.accent));
    }

    ui.add_space(10.0);

    let tracks: &[crate::vk::VkTrack] = match *st.vk_playlist_idx {
        None => &st.vk_cache.tracks,
        Some(idx) => st
            .vk_cache
            .playlists
            .get(idx)
            .map(|p| p.tracks.as_slice())
            .unwrap_or(&[]),
    };

    if tracks.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            let msg = if st.vk_syncing {
                "Загружаю список из VK..."
            } else {
                "Список пуст — нажми «Обновить из VK»"
            };
            ui.label(RichText::new(msg).font(font_reg(13.0)).color(pal.text_2));
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("vk_tracks_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, 50.0, tracks.len(), |ui, range| {
            for idx in range {
                let Some(vt) = tracks.get(idx) else {
                    continue;
                };
                let key = vt.key();
                let is_loading = st.vk_resolving_key == Some(key.as_str());
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                let hov_t = ui
                    .ctx()
                    .animate_bool_responsive(resp.id.with("vkh"), resp.hovered());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(11),
                    if is_loading {
                        mix(pal.bg, pal.accent, 0.16)
                    } else {
                        mix(pal.bg, pal.text, 0.055 * hov_t)
                    },
                );
                let max_w = (rect.width() - 78.0).max(80.0);
                crate::ui::widgets::paint_text_ellipsis(
                    ui.painter(),
                    pos2(rect.left() + 12.0, rect.top() + 16.0),
                    Align2::LEFT_CENTER,
                    &vt.title,
                    font_med(13.0),
                    if is_loading { pal.accent } else { pal.text },
                    max_w,
                );
                crate::ui::widgets::paint_text_ellipsis(
                    ui.painter(),
                    pos2(rect.left() + 12.0, rect.top() + 32.0),
                    Align2::LEFT_CENTER,
                    &vt.artist,
                    font_reg(11.5),
                    pal.text_2,
                    max_w,
                );
                let right_txt = if is_loading {
                    "Ищу...".to_string()
                } else {
                    format_time(vt.duration_sec as f64)
                };
                ui.painter().text(
                    pos2(rect.right() - 12.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    right_txt,
                    font_mono(11.0),
                    if is_loading { pal.accent } else { pal.text_2 },
                );
                if resp.clicked() && !is_loading {
                    act.vk_play = Some(vt.clone());
                }
                ui.add_space(4.0);
            }
        });
}

fn render_yandex_playlists(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    if st.cfg.yandex_token.is_none() {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(
                RichText::new("Яндекс Музыка не подключена")
                    .font(font_bold(16.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Подключи аккаунт в Настройках — «Моя волна», «Мне нравится» и аудио\nпойдут напрямую из Яндекса (с фоллбэком на SC / Hitmo без Плюса).",
                )
                .font(font_reg(12.5))
                .color(pal.text_2),
            );
            ui.add_space(14.0);
            if pill_button(ui, "Открыть Настройки", true, pal).clicked() {
                act.open_settings = true;
            }
        });
        return;
    }

    let on_wave = st.ym_section.is_none();
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let sync_lbl = if st.ym_syncing {
            "Синхр..."
        } else {
            "Обновить"
        };
        if pill_button(ui, sync_lbl, false, pal).clicked() && !st.ym_syncing {
            act.ym_sync = true;
        }
        let wave_lbl = format!("Моя волна · {}", st.ym_cache.wave.len());
        if pill_button(ui, &wave_lbl, on_wave, pal).clicked() {
            *st.ym_section = None;
        }
        if on_wave {
            let start_lbl = if st.ym_wave_active {
                "Волна играет"
            } else {
                "Запустить волну"
            };
            if pill_button(ui, start_lbl, st.ym_wave_active, pal).clicked() && !st.ym_wave_loading {
                act.ym_wave_start = true;
            }
        }
        let likes_lbl = format!("Мне нравится · {}", st.ym_cache.likes.len());
        if pill_button(ui, &likes_lbl, *st.ym_section == Some(0), pal).clicked() {
            *st.ym_section = Some(0);
        }
        for (i, pl) in st.ym_cache.playlists.iter().enumerate() {
            let lbl = format!("{} · {}", truncate_str(&pl.title, 20), pl.count);
            if pill_button(ui, &lbl, *st.ym_section == Some(i + 1), pal).clicked() {
                *st.ym_section = Some(i + 1);
            }
        }
    });

    if let Some(err) = st.ym_error {
        ui.add_space(6.0);
        ui.label(RichText::new(err).font(font_reg(12.0)).color(pal.accent));
    }

    ui.add_space(10.0);

    let tracks: &[crate::yandex::YmTrack] = match *st.ym_section {
        None => &st.ym_cache.wave,
        Some(0) => &st.ym_cache.likes,
        Some(idx) => st
            .ym_cache
            .playlists
            .get(idx - 1)
            .map(|p| p.tracks.as_slice())
            .unwrap_or(&[]),
    };

    if tracks.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            let msg = if st.ym_syncing || st.ym_wave_loading {
                "Загружаю треки из Яндекс Музыки..."
            } else {
                "Список пуст — нажми «Обновить»"
            };
            ui.label(RichText::new(msg).font(font_reg(13.0)).color(pal.text_2));
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("ym_tracks_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, 50.0, tracks.len(), |ui, range| {
            for idx in range {
                let Some(yt) = tracks.get(idx) else {
                    continue;
                };
                let key = yt.key();
                let is_loading = st.ym_resolving_key == Some(key.as_str());
                let is_wave_cur =
                    on_wave && st.ym_wave_active && st.ym_wave_idx == Some(idx);
                let is_liked = st.ym_cache.likes.iter().any(|l| l.id == yt.id);

                let (row_rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
                let like_rect = egui::Rect::from_center_size(
                    pos2(row_rect.right() - 62.0, row_rect.center().y),
                    vec2(30.0, 30.0),
                );
                let main_rect = egui::Rect::from_min_max(
                    row_rect.min,
                    pos2(like_rect.left() - 2.0, row_rect.max.y),
                );
                let resp = ui.interact(main_rect, ui.id().with(("ym_row", idx, &yt.id)), Sense::click());
                let like_resp =
                    ui.interact(like_rect, ui.id().with(("ym_like", idx, &yt.id)), Sense::click());
                let hov_t = ui
                    .ctx()
                    .animate_bool_responsive(resp.id.with("ymh"), resp.hovered() || like_resp.hovered());
                if resp.hovered() || like_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    row_rect,
                    CornerRadius::same(11),
                    if is_loading || is_wave_cur {
                        mix(pal.bg, pal.accent, 0.16)
                    } else {
                        mix(pal.bg, pal.text, 0.055 * hov_t)
                    },
                );
                let max_w = (main_rect.width() - 18.0).max(80.0);
                crate::ui::widgets::paint_text_ellipsis(
                    ui.painter(),
                    pos2(row_rect.left() + 12.0, row_rect.top() + 16.0),
                    Align2::LEFT_CENTER,
                    &yt.title,
                    font_med(13.0),
                    if is_loading || is_wave_cur {
                        pal.accent
                    } else {
                        pal.text
                    },
                    max_w,
                );
                crate::ui::widgets::paint_text_ellipsis(
                    ui.painter(),
                    pos2(row_rect.left() + 12.0, row_rect.top() + 32.0),
                    Align2::LEFT_CENTER,
                    &yt.artist,
                    font_reg(11.5),
                    pal.text_2,
                    max_w,
                );
                if like_resp.hovered() {
                    ui.painter()
                        .circle_filled(like_rect.center(), 13.0, pal.pill_on);
                }
                draw_icon(
                    ui.painter(),
                    like_rect.center(),
                    14.0,
                    if is_liked {
                        IconKind::HeartFilled
                    } else {
                        IconKind::Heart
                    },
                    if is_liked { pal.accent } else { pal.icon_dim },
                );
                let right_txt = if is_loading {
                    "Ищу...".to_string()
                } else {
                    format_time(yt.duration_sec as f64)
                };
                ui.painter().text(
                    pos2(row_rect.right() - 12.0, row_rect.center().y),
                    Align2::RIGHT_CENTER,
                    right_txt,
                    font_mono(11.0),
                    if is_loading { pal.accent } else { pal.text_2 },
                );
                if like_resp.clicked() {
                    act.ym_toggle_like = Some(yt.clone());
                } else if resp.clicked() && !is_loading {
                    act.ym_play = Some((yt.clone(), on_wave));
                }
                ui.add_space(4.0);
            }
        });
}

fn render_ytm_playlists(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    if st.cfg.ytm_token.is_none() {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(
                RichText::new("YouTube Music не подключена")
                    .font(font_bold(16.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Войди через Google в Настройках — лайки и плейлисты\nвозьмутся из YT Music (с фоллбэком аудио на SC / Hitmo).",
                )
                .font(font_reg(12.5))
                .color(pal.text_2),
            );
            ui.add_space(14.0);
            if pill_button(ui, "Открыть Настройки", true, pal).clicked() {
                act.open_settings = true;
            }
        });
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let sync_lbl = if st.ytm_syncing {
            "Синхр..."
        } else {
            "Обновить"
        };
        if pill_button(ui, sync_lbl, false, pal).clicked() && !st.ytm_syncing {
            act.ytm_sync = true;
        }
        let likes_lbl = format!("Мне нравится · {}", st.ytm_cache.likes.len());
        if pill_button(ui, &likes_lbl, st.ytm_playlist_idx.is_none(), pal).clicked() {
            *st.ytm_playlist_idx = None;
        }
        for (i, pl) in st.ytm_cache.playlists.iter().enumerate() {
            let lbl = format!("{} · {}", truncate_str(&pl.title, 20), pl.count);
            if pill_button(ui, &lbl, *st.ytm_playlist_idx == Some(i), pal).clicked() {
                *st.ytm_playlist_idx = Some(i);
            }
        }
    });

    if let Some(err) = st.ytm_error {
        ui.add_space(6.0);
        ui.label(RichText::new(err).font(font_reg(12.0)).color(pal.accent));
    }

    ui.add_space(10.0);

    let tracks: &[crate::ytm::YtmTrack] = match *st.ytm_playlist_idx {
        None => &st.ytm_cache.likes,
        Some(idx) => st
            .ytm_cache
            .playlists
            .get(idx)
            .map(|p| p.tracks.as_slice())
            .unwrap_or(&[]),
    };

    if tracks.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(36.0);
            let msg = if st.ytm_syncing {
                "Загружаю треки из YouTube Music..."
            } else {
                "Список пуст — нажми «Обновить»"
            };
            ui.label(RichText::new(msg).font(font_reg(13.0)).color(pal.text_2));
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("ytm_tracks_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, 50.0, tracks.len(), |ui, range| {
            for idx in range {
                let Some(yt) = tracks.get(idx) else {
                    continue;
                };
                let key = yt.key();
                let is_loading = st.ytm_resolving_key == Some(key.as_str());
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                let hov_t = ui
                    .ctx()
                    .animate_bool_responsive(resp.id.with("ytmh"), resp.hovered());
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                ui.painter().rect_filled(
                    rect,
                    CornerRadius::same(11),
                    if is_loading {
                        mix(pal.bg, pal.accent, 0.16)
                    } else {
                        mix(pal.bg, pal.text, 0.055 * hov_t)
                    },
                );
                let max_w = (rect.width() - 78.0).max(80.0);
                crate::ui::widgets::paint_text_ellipsis(
                    ui.painter(),
                    pos2(rect.left() + 12.0, rect.top() + 16.0),
                    Align2::LEFT_CENTER,
                    &yt.title,
                    font_med(13.0),
                    if is_loading { pal.accent } else { pal.text },
                    max_w,
                );
                crate::ui::widgets::paint_text_ellipsis(
                    ui.painter(),
                    pos2(rect.left() + 12.0, rect.top() + 32.0),
                    Align2::LEFT_CENTER,
                    &yt.artist,
                    font_reg(11.5),
                    pal.text_2,
                    max_w,
                );
                let right_txt = if is_loading {
                    "Ищу...".to_string()
                } else if yt.duration_sec > 0 {
                    format_time(yt.duration_sec as f64)
                } else {
                    String::new()
                };
                ui.painter().text(
                    pos2(rect.right() - 12.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    right_txt,
                    font_mono(11.0),
                    if is_loading { pal.accent } else { pal.text_2 },
                );
                if resp.clicked() && !is_loading {
                    act.ytm_play = Some(yt.clone());
                }
                ui.add_space(4.0);
            }
        });
}

fn open_external_url(ctx: &egui::Context, url: &str) {
    #[cfg(target_os = "android")]
    {
        let _ = ctx;
        crate::android::open_url(url);
    }
    #[cfg(not(target_os = "android"))]
    {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}

fn render_settings(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    ScrollArea::vertical()
        .id_salt("settings_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            section_card(ui, pal, "Источник онлайн-музыки", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for src in [
                        crate::model::OnlineSource::Auto,
                        crate::model::OnlineSource::SoundCloud,
                        crate::model::OnlineSource::Hitmo,
                    ] {
                        if pill_button(ui, src.label(), st.cfg.online_source == src, pal).clicked() {
                            st.cfg.online_source = src;
                            act.config_changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "В режиме «Авто» сначала пробуется SoundCloud; если он заблокирован, автоматически включается Hitmo.",
                    )
                    .font(font_reg(11.5))
                    .color(pal.text_2),
                );
            });

            ui.add_space(12.0);

            section_card(ui, pal, "VK Музыка (аккаунт)", |ui| {
                if st.cfg.vk_token.is_some() {
                    let name = st
                        .cfg
                        .vk_user_name
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Подключено");
                    ui.label(
                        RichText::new(format!(
                            "{name} · {} тр. · {} плейл.",
                            st.vk_cache.tracks.len(),
                            st.vk_cache.playlists.len()
                        ))
                        .font(font_med(13.0))
                        .color(pal.text),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Списки и плейлисты берутся из VK, аудио грузится через SC / Hitmo.",
                        )
                        .font(font_reg(11.5))
                        .color(pal.text_2),
                    );
                    if let Some(err) = st.vk_error {
                        ui.add_space(4.0);
                        ui.label(RichText::new(err).font(font_reg(11.5)).color(pal.accent));
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let lbl = if st.vk_syncing {
                            "Синхронизирую..."
                        } else {
                            "Синхронизировать"
                        };
                        if pill_button(ui, lbl, true, pal).clicked() && !st.vk_syncing {
                            act.vk_sync = true;
                        }
                        if pill_button(ui, "Выйти", false, pal).clicked() {
                            act.vk_logout = true;
                        }
                    });
                } else {
                    #[cfg(target_os = "android")]
                    {
                        ui.label(
                            RichText::new(
                                "Нажми «Войти в VK» — откроется встроенный вход (как в Moozza). Сессия подтянется автоматически.",
                            )
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        if pill_button(ui, "Войти в VK", true, pal).clicked() && !st.vk_syncing {
                            crate::android::open_vk_login();
                        }
                        ui.add_space(8.0);
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        ui.label(
                            RichText::new(
                                "1. Открой vk.ru/feed и войди в аккаунт.\n2. F12 → Сеть → вкладка HTML → нажми F5.\n3. ПКМ по запросу feed (именно vk.ru) → Копировать → как cURL (или заголовок Cookie).",
                            )
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            if pill_button(ui, "Открыть vk.ru", true, pal).clicked() {
                                open_external_url(ui.ctx(), crate::vk::VK_WEB_URL);
                            }
                        });
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 108.0).max(120.0);
                        let (_, submit) = styled_text_input(
                            ui,
                            st.vk_token_input,
                            "Вставь cURL или заголовок Cookie...",
                            false,
                            w,
                            36.0,
                            false,
                            pal,
                        );
                        let btn_lbl = if st.vk_syncing { "Вхожу..." } else { "Войти" };
                        if (pill_button(ui, btn_lbl, false, pal).clicked() || submit)
                            && !st.vk_syncing
                            && !st.vk_token_input.trim().is_empty()
                        {
                            act.vk_connect = Some(st.vk_token_input.trim().to_string());
                        }
                    });
                    if let Some(err) = st.vk_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).font(font_reg(11.5)).color(pal.accent));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Сессия хранится только локально. Без квоты 2222.")
                            .font(font_reg(11.0))
                            .color(pal.text_2),
                    );
                }
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Яндекс Музыка (аккаунт)", |ui| {
                if st.cfg.yandex_token.is_some() {
                    let name = st
                        .cfg
                        .yandex_user_name
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Подключено");
                    ui.label(RichText::new(name).font(font_med(13.5)).color(pal.text));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!(
                            "Мне нравится: {} · Плейлистов: {} · Волна: {}",
                            st.ym_cache.likes.len(),
                            st.ym_cache.playlists.len(),
                            st.ym_cache.wave.len()
                        ))
                        .font(font_reg(12.0))
                        .color(pal.text_2),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let sync_lbl = if st.ym_syncing { "Синхр..." } else { "Обновить" };
                        if pill_button(ui, sync_lbl, true, pal).clicked() && !st.ym_syncing {
                            act.ym_sync = true;
                        }
                        if pill_button(ui, "Выйти", false, pal).clicked() {
                            act.ym_logout = true;
                        }
                    });
                    if let Some(err) = st.ym_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).font(font_reg(11.5)).color(pal.accent));
                    }
                } else {
                    #[cfg(target_os = "android")]
                    {
                        ui.label(
                            RichText::new(
                                "Нажми «Войти в Яндекс» — откроется встроенный вход. Токен подтянется автоматически.",
                            )
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        if pill_button(ui, "Войти в Яндекс", true, pal).clicked() && !st.ym_syncing
                        {
                            crate::android::open_yandex_login();
                        }
                        ui.add_space(8.0);
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        ui.label(
                            RichText::new(
                                "1. Нажми «Открыть вход Яндекс» и войди в аккаунт.\n2. После редиректа скопируй всю ссылку из адресной строки (#access_token=...) и вставь ниже.",
                            )
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            if pill_button(ui, "Открыть вход Яндекс", true, pal).clicked() {
                                open_external_url(ui.ctx(), crate::yandex::YM_OAUTH_URL);
                            }
                        });
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 108.0).max(120.0);
                        let (_, submit) = styled_text_input(
                            ui,
                            st.ym_token_input,
                            "Вставь ссылку с access_token...",
                            false,
                            w,
                            36.0,
                            false,
                            pal,
                        );
                        let btn_lbl = if st.ym_syncing { "Вхожу..." } else { "Войти" };
                        if (pill_button(ui, btn_lbl, false, pal).clicked() || submit)
                            && !st.ym_syncing
                            && !st.ym_token_input.trim().is_empty()
                        {
                            act.ym_connect = Some(st.ym_token_input.trim().to_string());
                        }
                    });
                    if let Some(err) = st.ym_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).font(font_reg(11.5)).color(pal.accent));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Токен хранится локально. Аудио — напрямую с Яндекса (фоллбэк SC / Hitmo).",
                        )
                        .font(font_reg(11.0))
                        .color(pal.text_2),
                    );
                }
            });

            ui.add_space(12.0);

            section_card(ui, pal, "YouTube Music (аккаунт)", |ui| {
                if st.cfg.ytm_token.is_some() {
                    let name = st
                        .cfg
                        .ytm_user_name
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or("Подключено");
                    ui.label(RichText::new(name).font(font_med(13.5)).color(pal.text));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!(
                            "Мне нравится: {} · Плейлистов: {}",
                            st.ytm_cache.likes.len(),
                            st.ytm_cache.playlists.len()
                        ))
                        .font(font_reg(12.0))
                        .color(pal.text_2),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let sync_lbl = if st.ytm_syncing {
                            "Синхр..."
                        } else {
                            "Обновить"
                        };
                        if pill_button(ui, sync_lbl, true, pal).clicked() && !st.ytm_syncing {
                            act.ytm_sync = true;
                        }
                        if pill_button(ui, "Выйти", false, pal).clicked() {
                            act.ytm_logout = true;
                        }
                    });
                    if let Some(err) = st.ytm_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).font(font_reg(11.5)).color(pal.accent));
                    }
                } else {
                    #[cfg(target_os = "android")]
                    {
                        ui.label(
                            RichText::new(
                                "Нажми «Войти через Google» — откроется встроенный вход. Сессия YT Music подтянется автоматически.",
                            )
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        if pill_button(ui, "Войти через Google", true, pal).clicked()
                            && !st.ytm_syncing
                        {
                            crate::android::open_ytm_login();
                        }
                        ui.add_space(8.0);
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        ui.label(
                            RichText::new(
                                "1. Открой music.youtube.com и войди в Google.\n2. F12 → Сеть → обнови (F5) → ПКМ по любому запросу music.youtube.com → Копировать → как cURL (или заголовок Cookie).",
                            )
                            .font(font_reg(12.0))
                            .color(pal.text_2),
                        );
                        ui.add_space(8.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                            if pill_button(ui, "Открыть YouTube Music", true, pal).clicked() {
                                open_external_url(ui.ctx(), crate::ytm::YTM_URL);
                            }
                        });
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 108.0).max(120.0);
                        let (_, submit) = styled_text_input(
                            ui,
                            st.ytm_token_input,
                            "Вставь cURL или заголовок Cookie...",
                            false,
                            w,
                            36.0,
                            false,
                            pal,
                        );
                        let btn_lbl = if st.ytm_syncing { "Вхожу..." } else { "Войти" };
                        if (pill_button(ui, btn_lbl, false, pal).clicked() || submit)
                            && !st.ytm_syncing
                            && !st.ytm_token_input.trim().is_empty()
                        {
                            act.ytm_connect = Some(st.ytm_token_input.trim().to_string());
                        }
                    });
                    if let Some(err) = st.ytm_error {
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).font(font_reg(11.5)).color(pal.accent));
                    }
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(
                            "Куки хранятся локально. Аудио — напрямую с YouTube (фоллбэк SC / Hitmo).",
                        )
                        .font(font_reg(11.0))
                        .color(pal.text_2),
                    );
                }
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Внешний вид", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    for skin in SkinStyle::ALL {
                        if pill_button(ui, skin.label(), st.cfg.skin == skin, pal).clicked() {
                            st.cfg.skin = skin;
                            act.config_changed = true;
                        }
                    }
                });
                if st.cfg.skin == SkinStyle::Yandex {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Стиль Яндекс:")
                                .font(font_reg(12.5))
                                .color(pal.text_2),
                        );
                        for t in [YandexTheme::Dark, YandexTheme::Light] {
                            if pill_button(ui, t.label(), st.cfg.yandex_theme == t, pal).clicked() {
                                st.cfg.yandex_theme = t;
                                act.config_changed = true;
                            }
                        }
                    });
                }
                ui.add_space(10.0);
                if toggle_row_desc(
                    ui,
                    "Цвета обложки",
                    "Фон подстраивается под цвета текущего трека",
                    &mut st.cfg.dynamic_bg,
                    pal,
                ) {
                    act.config_changed = true;
                }
                if toggle_row_desc(
                    ui,
                    "Фон в такт музыке",
                    "Мягкое переливание и пульсация фона в ритме",
                    &mut st.cfg.reactive_bg,
                    pal,
                ) {
                    act.config_changed = true;
                }
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Громкость", |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 56.0).max(100.0);
                    let mut display_vol = if st.cfg.muted { 0.0 } else { st.cfg.volume };
                    if styled_slider(ui, w, &mut display_vol, 0.0..=1.0, pal) {
                        st.cfg.volume = display_vol.clamp(0.0, 1.0);
                        st.cfg.muted = st.cfg.volume <= 0.001;
                        act.volume_changed = true;
                        act.config_changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let pct = (display_vol * 100.0).round() as u32;
                        ui.label(
                            RichText::new(format!("{pct}%"))
                                .font(font_mono(12.0))
                                .color(pal.text),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let mute_lbl = if st.cfg.muted { "Вкл. звук" } else { "Без звука" };
                    if pill_button(ui, mute_lbl, st.cfg.muted, pal).clicked() {
                        st.cfg.muted = !st.cfg.muted;
                        act.volume_changed = true;
                        act.config_changed = true;
                    }
                    for p in [0.25f32, 0.5, 0.75, 1.0] {
                        let active = !st.cfg.muted && (st.cfg.volume - p).abs() < 0.02;
                        if pill_button(ui, &format!("{}%", (p * 100.0) as u32), active, pal)
                            .clicked()
                        {
                            st.cfg.volume = p;
                            st.cfg.muted = false;
                            act.volume_changed = true;
                            act.config_changed = true;
                        }
                    }
                });
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Скорость", |ui| {
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 56.0).max(100.0);
                    if styled_slider(ui, w, &mut st.cfg.speed, 0.5..=2.0, pal) {
                        act.speed_changed = true;
                        act.config_changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:.2}×", st.cfg.speed))
                                .font(font_mono(12.0))
                                .color(pal.text),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for s in [0.75f32, 1.0, 1.25, 1.5, 2.0] {
                        let active = (st.cfg.speed - s).abs() < 0.01;
                        if pill_button(ui, &format!("{s}×"), active, pal).clicked() {
                            st.cfg.speed = s;
                            act.speed_changed = true;
                            act.config_changed = true;
                        }
                    }
                });
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Эквалайзер", |ui| {
                if toggle_row(ui, "10-полосный EQ", &mut st.cfg.eq.enabled, pal) {
                    act.eq_changed = true;
                    act.config_changed = true;
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Преамп").font(font_reg(12.0)).color(pal.text_2));
                    let w = (ui.available_width() - 62.0).max(80.0);
                    if styled_slider(ui, w, &mut st.cfg.eq.preamp_db, -12.0..=6.0, pal) {
                        act.eq_changed = true;
                        act.config_changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{:+.1} dB", st.cfg.eq.preamp_db))
                                .font(font_mono(10.5))
                                .color(pal.text_2),
                        );
                    });
                });
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
                    for preset in EQ_PRESETS {
                        let is_match = st
                            .cfg
                            .eq
                            .bands_db
                            .iter()
                            .zip(preset.bands.iter())
                            .all(|(a, b)| (a - b).abs() < 0.15);
                        if pill_button(ui, preset.name, is_match, pal).clicked() {
                            st.cfg.eq.bands_db = preset.bands;
                            st.cfg.eq.enabled = true;
                            act.eq_changed = true;
                            act.config_changed = true;
                        }
                    }
                });
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let col_w = ((ui.available_width() - 9.0 * 4.0) / 10.0).max(24.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for i in 0..10 {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                                if eq_fader(
                                    ui,
                                    col_w,
                                    108.0,
                                    &mut st.cfg.eq.bands_db[i],
                                    pal,
                                    st.cfg.eq.enabled,
                                ) {
                                    act.eq_changed = true;
                                    act.config_changed = true;
                                }
                                ui.label(
                                    RichText::new(EQ_LABELS[i])
                                        .font(font_mono(9.5))
                                        .color(pal.text_2),
                                );
                                ui.label(
                                    RichText::new(format!("{:+.0}", st.cfg.eq.bands_db[i]))
                                        .font(font_mono(9.5))
                                        .color(if st.cfg.eq.enabled && st.cfg.eq.bands_db[i].abs() > 0.2 {
                                            pal.accent
                                        } else {
                                            pal.text_2
                                        }),
                                );
                            });
                        });
                    }
                });
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Папка треков", |ui| {
                let default_dir = crate::library::music_dir();
                ui.label(
                    RichText::new(format!("Основная: {}", default_dir.display()))
                        .font(font_mono(11.5))
                        .color(pal.text_2),
                );
                if !st.cfg.folders.is_empty() {
                    ui.add_space(6.0);
                    for (i, folder) in st.cfg.folders.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(folder.to_string_lossy().as_ref())
                                        .font(font_reg(12.0))
                                        .color(pal.text),
                                )
                                .truncate(),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(
                                    ui,
                                    IconKind::Trash,
                                    22.0,
                                    12.0,
                                    pal.icon_dim,
                                    pal.pill_on,
                                    "Удалить",
                                )
                                .clicked()
                                {
                                    act.remove_folder = Some(i);
                                }
                            });
                        });
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "+ Добавить папку", false, pal).clicked() {
                        act.add_folder = true;
                    }
                    if pill_button(ui, "Обновить", false, pal).clicked() {
                        act.rescan = true;
                    }
                });
            });

            ui.add_space(12.0);

            section_card(ui, pal, "Обновления", |ui| {
                ui.label(
                    RichText::new(format!("Текущая версия: v{}", crate::updater::CURRENT_VERSION))
                        .font(font_mono(11.5))
                        .color(pal.text_2),
                );
                if let Some(info) = st.update_available {
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(format!("Доступна новая версия v{}", info.version))
                            .font(font_med(13.0))
                            .color(pal.accent),
                    );
                } else if let Some(status) = st.update_status {
                    ui.add_space(4.0);
                    ui.label(RichText::new(status).font(font_reg(12.0)).color(pal.text_2));
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if st.update_installing {
                        ui.label(
                            RichText::new("Скачиваю и устанавливаю...")
                                .font(font_med(12.5))
                                .color(pal.accent),
                        );
                    } else if let Some(info) = st.update_available {
                        let lbl = format!("Обновить до v{}", info.version);
                        if pill_button(ui, &lbl, true, pal).clicked() {
                            act.install_update = true;
                        }
                    }
                    if !st.update_installing {
                        let chk_lbl = if st.update_checking {
                            "Проверяю..."
                        } else {
                            "Проверить обновления"
                        };
                        if pill_button(ui, chk_lbl, false, pal).clicked() && !st.update_checking {
                            act.check_update = true;
                        }
                    }
                });
            });

            ui.add_space(14.0);
        });
}

fn section_card(ui: &mut Ui, pal: &SkinPalette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.stroke))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).font(font_bold(13.5)).color(pal.text));
            ui.add_space(10.0);
            body(ui);
        });
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
