use crate::model::{
    AppConfig, AppView, EQ_LABELS, EQ_PRESETS, SkinStyle, SortOrder, Track, TrackLyrics,
    YandexTheme, format_time,
};
use crate::soundcloud::ScTrack;
use crate::theme::{SkinPalette, mix, with_alpha};
use crate::ui::widgets::{
    IconKind, draw_cover, draw_icon, eq_fader, font_bold, font_med, font_mono, font_reg,
    icon_button, pill_button, styled_slider, toggle_row, toggle_row_desc,
};
use egui::{
    Align, Align2, CornerRadius, Layout, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    TextureHandle, Ui, pos2, vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchSource {
    #[default]
    SoundCloud,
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
}

#[derive(Default)]
pub struct PanelActions {
    pub back_to_player: bool,
    pub toggle_play: bool,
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
    pub config_changed: bool,
    pub play_favorites: bool,
    pub play_playlist: Option<usize>,
    pub create_playlist: Option<String>,
    pub delete_playlist: Option<usize>,
    pub add_current_to_playlist: Option<usize>,
    pub remove_from_playlist: Option<(usize, usize)>,
}

pub fn render_subview(ui: &mut Ui, pal: &SkinPalette, st: &mut PanelState<'_>) -> PanelActions {
    let mut act = PanelActions::default();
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
        AppView::Player => {}
        AppView::Search => render_search(&mut b_ui, pal, st, &mut act),
        AppView::Queue => render_queue(&mut b_ui, pal, st, &mut act),
        AppView::Playlists => render_playlists(&mut b_ui, pal, st, &mut act),
        AppView::Lyrics => render_lyrics(&mut b_ui, pal, st, &mut act),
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
    let resp = child.add(
        egui::TextEdit::singleline(text)
            .frame(false)
            .hint_text(RichText::new(hint).color(pal.text_2).font(font_reg(13.0)))
            .font(font_reg(13.5))
            .text_color(pal.text)
            .desired_width(inner_rect.width()),
    );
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
    // Source switch: SoundCloud (online, no API key) | Локальные
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if pill_button(ui, "SoundCloud", *st.search_source == SearchSource::SoundCloud, pal).clicked() {
            *st.search_source = SearchSource::SoundCloud;
        }
        if pill_button(ui, "Локальные", *st.search_source == SearchSource::Local, pal).clicked() {
            *st.search_source = SearchSource::Local;
        }
        if *st.search_source == SearchSource::Local {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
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
                if pill_button(ui, "+ Файлы", false, pal).clicked() {
                    act.add_files = true;
                }
                if pill_button(ui, "+ Папка", false, pal).clicked() {
                    act.add_folder = true;
                }
            });
        }
    });

    ui.add_space(10.0);

    // Clean SoundCloud-style search bar
    let avail_w = ui.available_width();
    let is_sc = *st.search_source == SearchSource::SoundCloud;
    let hint = if is_sc {
        "Поиск треков в SoundCloud (Enter)..."
    } else {
        "Поиск по локальной медиатеке..."
    };
    let mut trigger_sc = false;
    if is_sc {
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
                trigger_sc = true;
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
    if trigger_sc && !st.search_query.trim().is_empty() {
        act.sc_search = Some(st.search_query.trim().to_string());
    }

    ui.add_space(10.0);

    if is_sc {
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
    if st.sc_searching {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(
                RichText::new("Ищу в SoundCloud...")
                    .font(font_med(14.5))
                    .color(pal.text_2),
            );
        });
        return;
    }

    if let Some(err) = st.sc_error {
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            ui.label(RichText::new(err).font(font_reg(13.0)).color(pal.text_2));
        });
        return;
    }

    if st.sc_results.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(60.0);
            ui.label(
                RichText::new("Поиск по SoundCloud")
                    .font(font_bold(16.0))
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Введи название трека или исполнителя и нажми Enter.\nРаботает без API-ключа.")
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

    // Pinned "Избранное" + custom playlists
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        let fav_label = format!("Избранное · {}", st.cfg.favorites.len());
        if pill_button(ui, &fav_label, st.selected_playlist.is_none(), pal).clicked() {
            *st.selected_playlist = None;
        }
        for (idx, pl) in st.cfg.playlists.iter().enumerate() {
            let active = *st.selected_playlist == Some(idx);
            let label = format!("{} · {}", pl.name, pl.tracks.len());
            if pill_button(ui, &label, active, pal).clicked() {
                *st.selected_playlist = Some(idx);
            }
        }
    });

    ui.add_space(12.0);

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

fn render_lyrics(ui: &mut Ui, pal: &SkinPalette, st: &PanelState<'_>, act: &mut PanelActions) {
    if st.lyrics_loading {
        ui.vertical_centered(|ui| {
            ui.add_space(84.0);
            ui.label(
                RichText::new("Ищу текст песни...")
                    .font(font_med(15.5))
                    .color(pal.text_2),
            );
        });
        return;
    }

    if st.lyrics.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(RichText::new("Текст не найден").font(font_bold(17.0)).color(pal.text));
            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Автопоиск по LRCLIB ничего не нашёл.\nМожно положить .lrc или .txt рядом с треком.",
                )
                .font(font_reg(13.0))
                .color(pal.text_2),
            );
        });
        return;
    }

    let active_idx = if st.lyrics.synced {
        st.lyrics
            .index_at((st.position_sec.max(0.0) * 1000.0) as u64)
    } else {
        None
    };

    ScrollArea::vertical()
        .id_salt("lyrics_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.add_space(24.0);
            if st.lyrics.synced {
                for (i, line) in st.lyrics.lines.iter().enumerate() {
                    let is_active = active_idx == Some(i);
                    let is_past = active_idx.map(|a| i < a).unwrap_or(false);
                    let text = if line.text.is_empty() {
                        "···"
                    } else {
                        &line.text
                    };
                    let color = if is_active {
                        pal.text
                    } else if is_past {
                        with_alpha(pal.text, 0.36)
                    } else {
                        with_alpha(pal.text, 0.56)
                    };
                    let font = if is_active {
                        font_bold(22.0)
                    } else {
                        font_med(16.0)
                    };
                    let resp = ui.add(
                        egui::Label::new(RichText::new(text).font(font).color(color))
                            .wrap()
                            .sense(Sense::click()),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        act.seek_sec = Some(line.time_ms as f64 / 1000.0);
                    }
                    if is_active && st.lyrics_auto_scroll {
                        resp.scroll_to_me(Some(Align::Center));
                    }
                    ui.add_space(14.0);
                }
            } else {
                ui.add(
                    egui::Label::new(
                        RichText::new(&st.lyrics.plain)
                            .font(font_reg(15.0))
                            .color(pal.text),
                    )
                    .wrap(),
                );
            }
            ui.add_space(40.0);
        });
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
