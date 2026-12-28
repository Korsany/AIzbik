use crate::model::{
    AppConfig, DrawerTab, EQ_LABELS, EQ_PRESETS, SkinStyle, SortOrder, Track, TrackLyrics,
    YandexTheme, format_time,
};
use crate::theme::{SkinPalette, mix, with_alpha};
use crate::ui::widgets::{
    IconKind, draw_icon, eq_fader, font_bold, font_med, font_mono, font_reg, icon_button,
    pill_button, styled_slider, toggle_row,
};
use egui::{
    Align, Align2, CornerRadius, Layout, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use std::path::{Path, PathBuf};

pub struct PanelState<'a> {
    pub tab: DrawerTab,
    pub cfg: &'a mut AppConfig,
    pub library: &'a [Track],
    pub filtered_indices: &'a [usize],
    pub queue: &'a [PathBuf],
    pub current_track: Option<&'a Path>,
    pub position_sec: f64,
    pub lyrics: &'a TrackLyrics,
    pub search_query: &'a mut String,
    pub focus_search: bool,
    pub only_favorites: &'a mut bool,
    pub sort_order: &'a mut SortOrder,
    pub scanning: bool,
    pub new_playlist_name: &'a mut String,
    pub selected_playlist: &'a mut Option<usize>,
    pub lyrics_auto_scroll: bool,
}

#[derive(Default)]
pub struct PanelActions {
    pub set_tab: Option<DrawerTab>,
    pub play_track: Option<PathBuf>,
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
    pub play_playlist: Option<usize>,
    pub create_playlist: Option<String>,
    pub delete_playlist: Option<usize>,
    pub add_current_to_playlist: Option<usize>,
    pub remove_from_playlist: Option<(usize, usize)>,
}

pub fn render_drawer(ui: &mut Ui, pal: &SkinPalette, st: &mut PanelState<'_>) -> PanelActions {
    let mut act = PanelActions::default();

    // Sleek segmented tab bar with sliding animated pill indicator
    ui.add_space(12.0);
    let inner_w = (ui.available_width() - 28.0).max(260.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        let tab_h = 36.0;
        let (bar_rect, _) = ui.allocate_exact_size(vec2(inner_w, tab_h), Sense::hover());
        ui.painter().rect_filled(
            bar_rect,
            CornerRadius::same(18),
            mix(pal.bg, pal.surface, 0.45),
        );
        ui.painter().rect_stroke(
            bar_rect,
            CornerRadius::same(18),
            Stroke::new(1.0, mix(pal.surface, pal.text, 0.08)),
            StrokeKind::Inside,
        );

        let count = DrawerTab::ALL.len() as f32;
        let cell_w = (inner_w - 6.0) / count;
        let active_idx = DrawerTab::ALL
            .iter()
            .position(|&t| t == st.tab)
            .unwrap_or(0) as f32;
        let anim_idx = ui
            .ctx()
            .animate_value_with_time(ui.id().with("tab_slide"), active_idx, 0.18);
        let indicator = egui::Rect::from_min_size(
            pos2(bar_rect.left() + 3.0 + anim_idx * cell_w, bar_rect.top() + 3.0),
            vec2(cell_w, tab_h - 6.0),
        );
        ui.painter().rect_filled(
            indicator,
            CornerRadius::same(15),
            mix(pal.surface, pal.text, 0.10),
        );

        for (i, t) in DrawerTab::ALL.into_iter().enumerate() {
            let cell = egui::Rect::from_min_size(
                pos2(bar_rect.left() + 3.0 + i as f32 * cell_w, bar_rect.top() + 3.0),
                vec2(cell_w, tab_h - 6.0),
            );
            let resp = ui.interact(cell, ui.id().with(("drawer_tab", i)), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let selected = st.tab == t;
            let fg = if selected {
                pal.text
            } else if resp.hovered() {
                mix(pal.text_2, pal.text, 0.6)
            } else {
                pal.text_2
            };
            let label = match t {
                DrawerTab::Library => "Треки",
                DrawerTab::Queue => "Очередь",
                DrawerTab::Playlists => "Списки",
                DrawerTab::Lyrics => "Текст",
                DrawerTab::Settings => "Звук",
            };
            let icon = match t {
                DrawerTab::Library => IconKind::Library,
                DrawerTab::Queue => IconKind::Queue,
                DrawerTab::Playlists => IconKind::Playlist,
                DrawerTab::Lyrics => IconKind::Lyrics,
                DrawerTab::Settings => IconKind::Sliders,
            };
            let show_text = cell_w >= 82.0;
            if show_text {
                let font = font_med(12.0);
                let galley = ui
                    .painter()
                    .layout_no_wrap(label.to_string(), font.clone(), fg);
                let icon_sz = 13.5;
                let gap = 7.0;
                let total_w = icon_sz + gap + galley.size().x;
                let start_x = cell.center().x - total_w * 0.5;
                draw_icon(
                    ui.painter(),
                    pos2(start_x + icon_sz * 0.5, cell.center().y),
                    icon_sz,
                    icon,
                    fg,
                );
                ui.painter().text(
                    pos2(start_x + icon_sz + gap, cell.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    font,
                    fg,
                );
            } else {
                draw_icon(ui.painter(), cell.center(), 15.0, icon, fg);
            }
            if resp.on_hover_text(t.label()).clicked() && !selected {
                act.set_tab = Some(t);
            }
        }
    });

    ui.add_space(10.0);

    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(14, 0))
        .show(ui, |ui| match st.tab {
            DrawerTab::Library => render_library(ui, pal, st, &mut act),
            DrawerTab::Queue => render_queue(ui, pal, st, &mut act),
            DrawerTab::Playlists => render_playlists(ui, pal, st, &mut act),
            DrawerTab::Lyrics => render_lyrics(ui, pal, st, &mut act),
            DrawerTab::Settings => render_settings(ui, pal, st, &mut act),
        });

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
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(11),
        mix(pal.surface, pal.text, 0.045),
    );
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(11),
        Stroke::new(1.0, mix(pal.surface, pal.text, 0.08)),
        StrokeKind::Inside,
    );

    let mut left_pad = 12.0;
    if leading_search {
        draw_icon(
            ui.painter(),
            pos2(rect.left() + 18.0, rect.center().y),
            14.0,
            IconKind::Search,
            pal.text_2,
        );
        left_pad = 34.0;
    }

    let show_clear = !text.is_empty() && leading_search;
    let right_pad = if show_clear { 30.0 } else { 10.0 };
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
            .hint_text(RichText::new(hint).color(pal.text_2).font(font_reg(12.5)))
            .font(font_reg(13.0))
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
            pos2(rect.right() - 16.0, rect.center().y),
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

fn render_library(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    // Search + actions
    let avail_w = ui.available_width();
    styled_text_input(
        ui,
        st.search_query,
        "Поиск по треку, автору, альбому...",
        st.focus_search,
        avail_w,
        36.0,
        true,
        pal,
    );
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if pill_button(ui, "+ Папка", false, pal).clicked() {
            act.add_folder = true;
        }
        if pill_button(ui, "+ Файлы", false, pal).clicked() {
            act.add_files = true;
        }
        let fav_col = if *st.only_favorites {
            pal.accent
        } else {
            pal.icon_dim
        };
        if icon_button(
            ui,
            if *st.only_favorites {
                IconKind::HeartFilled
            } else {
                IconKind::Heart
            },
            30.0,
            15.0,
            fav_col,
            pal.pill_on,
            "Только избранное",
        )
        .clicked()
        {
            *st.only_favorites = !*st.only_favorites;
        }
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
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = if st.scanning {
                "Сканирую...".to_string()
            } else {
                format!("{}", st.filtered_indices.len())
            };
            ui.label(RichText::new(text).font(font_mono(11.5)).color(pal.text_2));
        });
    });

    ui.add_space(6.0);

    // Compact sort pill strip (no ugly ComboBox!)
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for order in SortOrder::ALL {
            let active = *st.sort_order == order;
            let f = font_med(11.0);
            let g = ui.painter().layout_no_wrap(order.label().to_string(), f.clone(), pal.text);
            let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 16.0, 22.0), Sense::click());
            if resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            let bg = if active {
                with_alpha(pal.accent, 0.18)
            } else if resp.hovered() {
                pal.pill
            } else {
                egui::Color32::TRANSPARENT
            };
            ui.painter().rect_filled(r, CornerRadius::same(11), bg);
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

    ui.add_space(8.0);

    if st.filtered_indices.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            let msg = if st.library.is_empty() {
                "Медиатека пуста"
            } else {
                "Ничего не найдено"
            };
            ui.label(RichText::new(msg).font(font_bold(15.5)).color(pal.text));
            ui.add_space(4.0);
            let sub = if st.library.is_empty() {
                "Выбери папку или перетащи MP3 / FLAC / OGG прямо в окно"
            } else {
                "Попробуй изменить поисковый запрос"
            };
            ui.label(RichText::new(sub).font(font_reg(12.5)).color(pal.text_2));
            if st.library.is_empty() {
                ui.add_space(16.0);
                if pill_button(ui, "Открыть папку с музыкой", true, pal).clicked() {
                    act.add_folder = true;
                }
            }
        });
        return;
    }

    let row_h = 52.0;
    let total_rows = st.filtered_indices.len();
    ScrollArea::vertical()
        .id_salt("library_scroll")
        .auto_shrink([false, false])
        .show_rows(ui, row_h, total_rows, |ui, range| {
            for row_idx in range {
                let Some(&lib_idx) = st.filtered_indices.get(row_idx) else {
                    continue;
                };
                let Some(track) = st.library.get(lib_idx) else {
                    continue;
                };
                let is_cur = st.current_track == Some(track.path.as_path());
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
                    with_alpha(pal.accent, if pal.dark { 0.14 } else { 0.16 })
                } else {
                    mix(pal.surface, pal.text, 0.055 * hov_t)
                };
                ui.painter().rect_filled(rect, CornerRadius::same(12), bg);

                if is_cur {
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            rect.left_top() + vec2(6.0, 13.0),
                            vec2(3.0, rect.height() - 26.0),
                        ),
                        CornerRadius::same(2),
                        pal.accent,
                    );
                }

                let inner = rect.shrink2(vec2(14.0, 6.0));
                let title_col = if is_cur { pal.accent } else { pal.text };
                ui.painter().text(
                    pos2(inner.left() + if is_cur { 4.0 } else { 0.0 }, inner.top() + 9.0),
                    Align2::LEFT_CENTER,
                    truncate_str(track.display_title(), 40),
                    font_med(13.5),
                    title_col,
                );
                let sub = if track.album.is_empty() {
                    track.display_artist().to_string()
                } else {
                    format!("{} · {}", track.display_artist(), track.album)
                };
                ui.painter().text(
                    pos2(inner.left() + if is_cur { 4.0 } else { 0.0 }, inner.top() + 27.0),
                    Align2::LEFT_CENTER,
                    truncate_str(&sub, 44),
                    font_reg(11.5),
                    pal.text_2,
                );

                // Duration
                ui.painter().text(
                    pos2(inner.right() - 52.0, inner.center().y),
                    Align2::RIGHT_CENTER,
                    format_time(track.duration_sec as f64),
                    font_mono(11.0),
                    pal.text_2,
                );

                // Heart button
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

                // Queue button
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

fn render_queue(ui: &mut Ui, pal: &SkinPalette, st: &PanelState<'_>, act: &mut PanelActions) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("В очереди: {}", st.queue.len()))
                .font(font_med(12.5))
                .color(pal.text_2),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !st.queue.is_empty() && pill_button(ui, "Очистить", false, pal).clicked() {
                act.clear_queue = true;
            }
        });
    });
    ui.add_space(8.0);

    if st.queue.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(56.0);
            ui.label(RichText::new("Очередь пуста").font(font_bold(15.0)).color(pal.text));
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
                let is_cur = st.current_track == Some(path.as_path());

                ui.horizontal(|ui| {
                    let row_w = (ui.available_width() - 80.0).max(120.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 44.0), Sense::click());
                    let hov_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("qh"), resp.hovered());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(10),
                        if is_cur {
                            with_alpha(pal.accent, 0.14)
                        } else {
                            mix(pal.surface, pal.text, 0.055 * hov_t)
                        },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 14.0),
                        Align2::LEFT_CENTER,
                        truncate_str(&title, 34),
                        font_med(13.0),
                        if is_cur { pal.accent } else { pal.text },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 30.0),
                        Align2::LEFT_CENTER,
                        truncate_str(artist, 36),
                        font_reg(11.0),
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
        let w = (ui.available_width() - 96.0).max(120.0);
        let (_, submit) = styled_text_input(
            ui,
            st.new_playlist_name,
            "Название плейлиста...",
            false,
            w,
            34.0,
            false,
            pal,
        );
        if (pill_button(ui, "Создать", true, pal).clicked() || submit)
            && !st.new_playlist_name.trim().is_empty()
        {
            act.create_playlist = Some(st.new_playlist_name.trim().to_string());
            st.new_playlist_name.clear();
        }
    });

    ui.add_space(10.0);

    if st.cfg.playlists.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(50.0);
            ui.label(RichText::new("Нет плейлистов").font(font_bold(15.0)).color(pal.text));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Создай первый и добавляй в него треки")
                    .font(font_reg(12.5))
                    .color(pal.text_2),
            );
        });
        return;
    }

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (idx, pl) in st.cfg.playlists.iter().enumerate() {
            let active = *st.selected_playlist == Some(idx);
            let label = format!("{} · {}", pl.name, pl.tracks.len());
            if pill_button(ui, &label, active, pal).clicked() {
                *st.selected_playlist = Some(idx);
            }
        }
    });

    if st.selected_playlist.is_none() {
        *st.selected_playlist = Some(0);
    }
    let Some(sel_idx) = *st.selected_playlist else {
        return;
    };
    let Some(pl) = st.cfg.playlists.get(sel_idx) else {
        *st.selected_playlist = None;
        return;
    };

    ui.add_space(10.0);
    ui.horizontal(|ui| {
        if pill_button(ui, "Играть все", true, pal).clicked() {
            act.play_playlist = Some(sel_idx);
        }
        if st.current_track.is_some() && pill_button(ui, "+ Текущий", false, pal).clicked() {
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

    ui.add_space(8.0);
    ScrollArea::vertical()
        .id_salt("playlist_tracks_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if pl.tracks.is_empty() {
                ui.label(RichText::new("Плейлист пока пуст.").color(pal.text_2));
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
                let is_cur = st.current_track == Some(path.as_path());
                ui.horizontal(|ui| {
                    let row_w = (ui.available_width() - 28.0).max(120.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 44.0), Sense::click());
                    let hov_t = ui
                        .ctx()
                        .animate_bool_responsive(resp.id.with("plh"), resp.hovered());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(10),
                        if is_cur {
                            with_alpha(pal.accent, 0.14)
                        } else {
                            mix(pal.surface, pal.text, 0.055 * hov_t)
                        },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 14.0),
                        Align2::LEFT_CENTER,
                        truncate_str(&title, 36),
                        font_med(13.0),
                        if is_cur { pal.accent } else { pal.text },
                    );
                    ui.painter().text(
                        pos2(rect.left() + 12.0, rect.top() + 30.0),
                        Align2::LEFT_CENTER,
                        truncate_str(artist, 38),
                        font_reg(11.0),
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
                        "Убрать",
                    )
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
    if st.lyrics.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(68.0);
            ui.label(RichText::new("Текст не найден").font(font_bold(16.0)).color(pal.text));
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Положи .lrc или .txt рядом с треком\nили вшей текст в тег LYRICS",
                )
                .font(font_reg(12.5))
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
            ui.add_space(20.0);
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
                        with_alpha(pal.text, 0.54)
                    };
                    let font = if is_active {
                        font_bold(20.5)
                    } else {
                        font_med(15.5)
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
                    ui.add_space(12.0);
                }
            } else {
                ui.add(
                    egui::Label::new(
                        RichText::new(&st.lyrics.plain)
                            .font(font_reg(14.5))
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
            // Appearance bento card
            section_card(ui, pal, "Оформление", |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for skin in SkinStyle::ALL {
                        if pill_button(ui, skin.label(), st.cfg.skin == skin, pal).clicked() {
                            st.cfg.skin = skin;
                            act.config_changed = true;
                        }
                    }
                });
                if st.cfg.skin == SkinStyle::Yandex {
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Тема Яндекс:")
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
                if toggle_row(ui, "Цвет от обложки", &mut st.cfg.dynamic_bg, pal) {
                    act.config_changed = true;
                }
                if toggle_row(ui, "Волна на всех скинах", &mut st.cfg.waveform_enabled, pal) {
                    act.config_changed = true;
                }
                if toggle_row(ui, "Бейдж формата и битрейта", &mut st.cfg.show_tech_badge, pal) {
                    act.config_changed = true;
                }
            });

            ui.add_space(10.0);

            // Speed card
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

            ui.add_space(10.0);

            // 10-band EQ card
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

            ui.add_space(10.0);

            // Folders card
            section_card(ui, pal, "Папки медиатеки", |ui| {
                if st.cfg.folders.is_empty() {
                    ui.label(
                        RichText::new("Папки не добавлены.")
                            .font(font_reg(12.5))
                            .color(pal.text_2),
                    );
                } else {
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
        });
}

fn section_card(ui: &mut Ui, pal: &SkinPalette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(mix(pal.surface, pal.text, 0.035))
        .stroke(Stroke::new(1.0, mix(pal.surface, pal.text, 0.07)))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(egui::Margin::same(14))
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
