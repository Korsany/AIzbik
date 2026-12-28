use crate::model::{
    AppConfig, DrawerTab, EQ_LABELS, EQ_PRESETS, SkinStyle, SortOrder, Track, TrackLyrics,
    YandexTheme, format_time,
};
use crate::theme::{SkinPalette, with_alpha};
use crate::ui::widgets::{IconKind, icon_button, pill_button};
use egui::{Align, CornerRadius, FontId, Layout, RichText, ScrollArea, Sense, Stroke, Ui, vec2};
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
    pub close_drawer: bool,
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

    // Header + tabs
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.add_space(14.0);
        ui.spacing_mut().item_spacing.x = 6.0;
        for t in DrawerTab::ALL {
            if pill_button(ui, t.label(), st.tab == t, pal).clicked() {
                act.set_tab = Some(t);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(10.0);
            if icon_button(
                ui,
                IconKind::Close,
                26.0,
                14.0,
                pal.icon_dim,
                pal.pill_on,
                "Закрыть панель (Tab)",
            )
            .clicked()
            {
                act.close_drawer = true;
            }
        });
    });

    ui.add_space(8.0);
    let div = ui.available_rect_before_wrap();
    ui.painter().line_segment(
        [div.left_top(), div.right_top()],
        Stroke::new(1.0, pal.stroke),
    );
    ui.add_space(6.0);

    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(14, 4))
        .show(ui, |ui| match st.tab {
            DrawerTab::Library => render_library(ui, pal, st, &mut act),
            DrawerTab::Queue => render_queue(ui, pal, st, &mut act),
            DrawerTab::Playlists => render_playlists(ui, pal, st, &mut act),
            DrawerTab::Lyrics => render_lyrics(ui, pal, st, &mut act),
            DrawerTab::Settings => render_settings(ui, pal, st, &mut act),
        });

    act
}

fn render_library(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    // Action toolbar
    ui.horizontal(|ui| {
        if pill_button(ui, "+ Папка", false, pal).clicked() {
            act.add_folder = true;
        }
        if pill_button(ui, "+ Файлы", false, pal).clicked() {
            act.add_files = true;
        }
        if icon_button(
            ui,
            IconKind::Refresh,
            28.0,
            15.0,
            if st.scanning { pal.accent } else { pal.icon_dim },
            pal.pill_on,
            "Пересканировать медиатеку",
        )
        .clicked()
        {
            act.rescan = true;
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
            28.0,
            15.0,
            fav_col,
            pal.pill_on,
            "Только избранное",
        )
        .clicked()
        {
            *st.only_favorites = !*st.only_favorites;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let text = if st.scanning {
                "Сканирую...".to_string()
            } else {
                format!("{} тр.", st.filtered_indices.len())
            };
            ui.label(RichText::new(text).size(11.5).color(pal.text_2));
        });
    });

    ui.add_space(6.0);

    // Search + Sort row
    ui.horizontal(|ui| {
        let search_w = (ui.available_width() - 122.0).max(120.0);
        let te = egui::TextEdit::singleline(st.search_query)
            .hint_text("Поиск по треку, автору, альбому...")
            .desired_width(search_w)
            .margin(vec2(10.0, 6.0));
        let resp = ui.add(te);
        if st.focus_search {
            resp.request_focus();
        }
        if !st.search_query.is_empty()
            && icon_button(
                ui,
                IconKind::Close,
                22.0,
                12.0,
                pal.icon_dim,
                pal.pill_on,
                "Очистить",
            )
            .clicked()
        {
            st.search_query.clear();
        }

        egui::ComboBox::from_id_salt("sort_combo")
            .selected_text(st.sort_order.label())
            .width(102.0)
            .show_ui(ui, |ui| {
                for order in SortOrder::ALL {
                    ui.selectable_value(st.sort_order, order, order.label());
                }
            });
    });

    ui.add_space(8.0);

    if st.filtered_indices.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            let msg = if st.library.is_empty() {
                "Медиатека пуста.\nДобавь папку или перетащи аудиофайлы прямо в окно."
            } else {
                "Ничего не найдено."
            };
            ui.label(RichText::new(msg).color(pal.text_2).size(13.5));
            if st.library.is_empty() {
                ui.add_space(12.0);
                if pill_button(ui, "Выбрать папку с музыкой", true, pal).clicked() {
                    act.add_folder = true;
                }
            }
        });
        return;
    }

    let row_h = 48.0;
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

                let (rect, resp) = ui.allocate_exact_size(
                    vec2(ui.available_width(), row_h - 2.0),
                    Sense::click(),
                );
                let hovered = resp.hovered();
                if hovered {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let bg = if is_cur {
                    pal.pill_on
                } else if hovered {
                    pal.pill
                } else {
                    egui::Color32::TRANSPARENT
                };
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(10), bg);
                if is_cur {
                    ui.painter().rect_filled(
                        egui::Rect::from_min_size(
                            rect.left_top() + vec2(4.0, 11.0),
                            vec2(3.0, rect.height() - 22.0),
                        ),
                        CornerRadius::same(2),
                        pal.accent,
                    );
                }

                let inner = rect.shrink2(vec2(12.0, 5.0));
                let mut text_rect = inner;
                text_rect.max.x -= 92.0;

                ui.painter().text(
                    egui::pos2(text_rect.left(), text_rect.top() + 9.0),
                    egui::Align2::LEFT_CENTER,
                    truncate_str(track.display_title(), 42),
                    FontId::proportional(13.5),
                    if is_cur { pal.accent } else { pal.text },
                );
                let sub = if track.album.is_empty() {
                    track.display_artist().to_string()
                } else {
                    format!("{} · {}", track.display_artist(), track.album)
                };
                ui.painter().text(
                    egui::pos2(text_rect.left(), text_rect.top() + 27.0),
                    egui::Align2::LEFT_CENTER,
                    truncate_str(&sub, 48),
                    FontId::proportional(11.5),
                    pal.text_2,
                );

                // Duration
                ui.painter().text(
                    egui::pos2(inner.right() - 48.0, inner.center().y),
                    egui::Align2::RIGHT_CENTER,
                    format_time(track.duration_sec as f64),
                    FontId::monospace(11.0),
                    pal.text_2,
                );

                // Right mini buttons (favorite + enqueue)
                let fav_rect = egui::Rect::from_center_size(
                    egui::pos2(inner.right() - 28.0, inner.center().y),
                    vec2(22.0, 22.0),
                );
                let fav_resp = ui.interact(
                    fav_rect,
                    ui.id().with(("lib_fav", row_idx)),
                    Sense::click(),
                );
                if hovered || is_fav {
                    crate::ui::widgets::draw_icon(
                        ui.painter(),
                        fav_rect.center(),
                        13.0,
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
                    egui::pos2(inner.right() - 6.0, inner.center().y),
                    vec2(22.0, 22.0),
                );
                let add_resp = ui.interact(
                    add_rect,
                    ui.id().with(("lib_add", row_idx)),
                    Sense::click(),
                );
                if hovered {
                    crate::ui::widgets::draw_icon(
                        ui.painter(),
                        add_rect.center(),
                        13.0,
                        IconKind::Plus,
                        pal.icon_dim,
                    );
                }
                let add_clicked = add_resp.on_hover_text("В очередь").clicked();
                if add_clicked {
                    act.enqueue_track = Some(track.path.clone());
                }

                if resp.clicked() && !fav_resp.clicked() && !add_clicked {
                    act.play_track = Some(track.path.clone());
                }

                ui.add_space(2.0);
            }
        });
}

fn render_queue(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &PanelState<'_>,
    act: &mut PanelActions,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!("Треков в очереди: {}", st.queue.len()))
                .size(12.5)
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
            ui.add_space(48.0);
            ui.label(RichText::new("Очередь пуста.").color(pal.text_2));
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
                    let row_w = (ui.available_width() - 82.0).max(120.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 40.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(8),
                        if is_cur {
                            pal.pill_on
                        } else if resp.hovered() {
                            pal.pill
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 10.0, rect.top() + 13.0),
                        egui::Align2::LEFT_CENTER,
                        truncate_str(&title, 36),
                        FontId::proportional(13.0),
                        if is_cur { pal.accent } else { pal.text },
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 10.0, rect.top() + 28.0),
                        egui::Align2::LEFT_CENTER,
                        truncate_str(artist, 38),
                        FontId::proportional(11.0),
                        pal.text_2,
                    );
                    if resp.clicked() {
                        act.play_from_queue = Some(idx);
                    }

                    if icon_button(
                        ui,
                        IconKind::ChevronUp,
                        22.0,
                        12.0,
                        pal.icon_dim,
                        pal.pill_on,
                        "Выше",
                    )
                    .clicked()
                    {
                        act.move_queue_up = Some(idx);
                    }
                    if icon_button(
                        ui,
                        IconKind::ChevronDown,
                        22.0,
                        12.0,
                        pal.icon_dim,
                        pal.pill_on,
                        "Ниже",
                    )
                    .clicked()
                    {
                        act.move_queue_down = Some(idx);
                    }
                    if icon_button(
                        ui,
                        IconKind::Trash,
                        22.0,
                        12.0,
                        pal.icon_dim,
                        pal.pill_on,
                        "Убрать",
                    )
                    .clicked()
                    {
                        act.remove_from_queue = Some(idx);
                    }
                });
                ui.add_space(2.0);
            }
        });
}

fn render_playlists(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &mut PanelState<'_>,
    act: &mut PanelActions,
) {
    // Create new playlist row
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 96.0).max(120.0);
        let resp = ui.add(
            egui::TextEdit::singleline(st.new_playlist_name)
                .hint_text("Новый плейлист...")
                .desired_width(w)
                .margin(vec2(10.0, 6.0)),
        );
        let submit = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if (pill_button(ui, "Создать", true, pal).clicked() || submit)
            && !st.new_playlist_name.trim().is_empty()
        {
            act.create_playlist = Some(st.new_playlist_name.trim().to_string());
            st.new_playlist_name.clear();
        }
    });

    ui.add_space(8.0);

    if st.cfg.playlists.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(
                RichText::new("Создай первый плейлист и добавляй в него треки.")
                    .color(pal.text_2),
            );
        });
        return;
    }

    // Playlist pills
    ui.horizontal_wrapped(|ui| {
        for (idx, pl) in st.cfg.playlists.iter().enumerate() {
            let active = *st.selected_playlist == Some(idx);
            let label = format!("{} ({})", pl.name, pl.tracks.len());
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
        if st.current_track.is_some()
            && pill_button(ui, "+ Текущий трек", false, pal).clicked()
        {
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
                    let row_w = (ui.available_width() - 30.0).max(120.0);
                    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 40.0), Sense::click());
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(
                        rect,
                        CornerRadius::same(8),
                        if is_cur {
                            pal.pill_on
                        } else if resp.hovered() {
                            pal.pill
                        } else {
                            egui::Color32::TRANSPARENT
                        },
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 10.0, rect.top() + 13.0),
                        egui::Align2::LEFT_CENTER,
                        truncate_str(&title, 38),
                        FontId::proportional(13.0),
                        if is_cur { pal.accent } else { pal.text },
                    );
                    ui.painter().text(
                        egui::pos2(rect.left() + 10.0, rect.top() + 28.0),
                        egui::Align2::LEFT_CENTER,
                        truncate_str(artist, 40),
                        FontId::proportional(11.0),
                        pal.text_2,
                    );
                    if resp.clicked() {
                        act.play_track = Some(path.clone());
                    }
                    if icon_button(
                        ui,
                        IconKind::Close,
                        22.0,
                        12.0,
                        pal.icon_dim,
                        pal.pill_on,
                        "Удалить из плейлиста",
                    )
                    .clicked()
                    {
                        act.remove_from_playlist = Some((sel_idx, t_idx));
                    }
                });
                ui.add_space(2.0);
            }
        });
}

fn render_lyrics(
    ui: &mut Ui,
    pal: &SkinPalette,
    st: &PanelState<'_>,
    act: &mut PanelActions,
) {
    if st.lyrics.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(
                RichText::new("Текст не найден")
                    .size(16.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Положи файл с расширением .lrc или .txt\nрядом с треком (с тем же именем)\nили вшей текст в тег LYRICS.",
                )
                .size(12.5)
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
            ui.add_space(16.0);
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
                        with_alpha(pal.text, 0.45)
                    } else {
                        with_alpha(pal.text, 0.58)
                    };
                    let font = FontId::proportional(if is_active { 19.0 } else { 15.0 });
                    let rich = if is_active {
                        RichText::new(text).font(font).strong().color(color)
                    } else {
                        RichText::new(text).font(font).color(color)
                    };
                    let resp = ui.add(
                        egui::Label::new(rich)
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
                    ui.add_space(10.0);
                }
            } else {
                ui.add(
                    egui::Label::new(
                        RichText::new(&st.lyrics.plain)
                            .size(14.5)
                            .color(pal.text),
                    )
                    .wrap(),
                );
            }
            ui.add_space(32.0);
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
            // Skins card
            section_card(ui, pal, "Внешний вид", |ui| {
                ui.horizontal_wrapped(|ui| {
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
                        ui.label(RichText::new("Тема Яндекс:").size(12.5).color(pal.text_2));
                        for t in [YandexTheme::Dark, YandexTheme::Light] {
                            if pill_button(ui, t.label(), st.cfg.yandex_theme == t, pal).clicked() {
                                st.cfg.yandex_theme = t;
                                act.config_changed = true;
                            }
                        }
                    });
                }
                ui.add_space(8.0);
                if ui
                    .checkbox(&mut st.cfg.dynamic_bg, "Динамический цвет от обложки")
                    .changed()
                {
                    act.config_changed = true;
                }
                if ui
                    .checkbox(&mut st.cfg.waveform_enabled, "Показывать волну на всех скинах")
                    .changed()
                {
                    act.config_changed = true;
                }
                if ui
                    .checkbox(&mut st.cfg.show_tech_badge, "Показывать формат и битрейт")
                    .changed()
                {
                    act.config_changed = true;
                }
            });

            ui.add_space(10.0);

            // Speed card
            section_card(ui, pal, "Скорость воспроизведения", |ui| {
                ui.horizontal(|ui| {
                    let slider = egui::Slider::new(&mut st.cfg.speed, 0.5..=2.0)
                        .step_by(0.05)
                        .suffix("×");
                    if ui.add(slider).changed() {
                        act.speed_changed = true;
                        act.config_changed = true;
                    }
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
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

            // 10-band Equalizer card
            section_card(ui, pal, "Эквалайзер (10 полос)", |ui| {
                ui.horizontal(|ui| {
                    if ui.checkbox(&mut st.cfg.eq.enabled, "Включён").changed() {
                        act.eq_changed = true;
                        act.config_changed = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("Преамп: {:+.1} dB", st.cfg.eq.preamp_db))
                                .size(11.5)
                                .color(pal.text_2),
                        );
                    });
                });
                if ui
                    .add(egui::Slider::new(&mut st.cfg.eq.preamp_db, -12.0..=6.0).text("Преамп (dB)"))
                    .changed()
                {
                    act.eq_changed = true;
                    act.config_changed = true;
                }
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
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
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let col_w = ((ui.available_width() - 9.0 * 4.0) / 10.0).max(24.0);
                    ui.spacing_mut().item_spacing.x = 4.0;
                    for i in 0..10 {
                        ui.vertical(|ui| {
                            ui.set_width(col_w);
                            ui.with_layout(Layout::top_down(Align::Center), |ui| {
                                let slider = egui::Slider::new(
                                    &mut st.cfg.eq.bands_db[i],
                                    -12.0..=12.0,
                                )
                                .vertical()
                                .show_value(false);
                                if ui.add_sized([col_w, 108.0], slider).changed() {
                                    act.eq_changed = true;
                                    act.config_changed = true;
                                }
                                ui.label(
                                    RichText::new(EQ_LABELS[i])
                                        .font(FontId::monospace(10.0))
                                        .color(pal.text_2),
                                );
                                ui.label(
                                    RichText::new(format!("{:+.0}", st.cfg.eq.bands_db[i]))
                                        .font(FontId::monospace(9.5))
                                        .color(if st.cfg.eq.bands_db[i].abs() > 0.2 {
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

            // Library folders card
            section_card(ui, pal, "Папки медиатеки", |ui| {
                if st.cfg.folders.is_empty() {
                    ui.label(RichText::new("Папки не добавлены.").color(pal.text_2));
                } else {
                    for (i, folder) in st.cfg.folders.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(folder.to_string_lossy().as_ref())
                                        .size(12.0)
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
                                    "Удалить папку",
                                )
                                .clicked()
                                {
                                    act.remove_folder = Some(i);
                                }
                            });
                        });
                    }
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if pill_button(ui, "+ Добавить папку", false, pal).clicked() {
                        act.add_folder = true;
                    }
                    if pill_button(ui, "Пересканировать", false, pal).clicked() {
                        act.rescan = true;
                    }
                });
            });

            ui.add_space(10.0);
            ui.label(
                RichText::new(
                    "Хоткеи: Space — пауза, ←/→ — треки, ↑/↓ — громкость, M — звук, S — шафл, R — повтор, L — текст, Q — очередь, Tab — панель, Ctrl+F — поиск",
                )
                .size(11.0)
                .color(pal.text_2),
            );
            ui.add_space(12.0);
        });
}

fn section_card(ui: &mut Ui, pal: &SkinPalette, title: &str, body: impl FnOnce(&mut Ui)) {
    egui::Frame::NONE
        .fill(pal.card)
        .stroke(Stroke::new(1.0, pal.stroke))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title)
                    .size(13.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(8.0);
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
