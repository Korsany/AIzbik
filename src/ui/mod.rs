pub mod panels;
pub mod player;
pub mod widgets;

use crate::audio::{AudioCmd, AudioEngine, AudioEvent, compute_waveform};
use crate::library;
use crate::lyrics;
use crate::media_keys::{MediaKeyCmd, MediaKeyService};
use crate::model::{
    AppConfig, AppView, Playlist, RepeatMode, SkinStyle, SortOrder, Track, TrackLyrics,
};
use crate::soundcloud::{self, ScTrack};
use crate::theme::{CoverStats, SkinPalette, cover_stats, palette_for, with_alpha};
use crate::ui::panels::{PanelActions, PanelState, SearchSource, render_subview};
use crate::ui::player::{PlayerActions, PlayerViewState, render_player};
use crate::ui::widgets::{font_med, font_reg, paint_reactive_bg};
use crossbeam_channel::{Receiver, Sender, unbounded};
use egui::{
    Align2, Color32, ColorImage, CornerRadius, Stroke, TextureHandle, TextureOptions, pos2, vec2,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

enum BgResult {
    ScanDone(Vec<Track>),
    FolderPicked(PathBuf),
    FilesPicked(Vec<PathBuf>),
    CoverLoaded {
        path: PathBuf,
        image: Option<ColorImage>,
        stats: Option<CoverStats>,
    },
    WaveformLoaded {
        path: PathBuf,
        peaks: Vec<f32>,
    },
    LyricsLoaded {
        path: PathBuf,
        lyrics: TrackLyrics,
    },
    ScSearchDone {
        query: String,
        result: Result<Vec<ScTrack>, String>,
    },
    ScThumbLoaded {
        id: u64,
        image: ColorImage,
    },
    ScTrackReady {
        id: u64,
        result: Result<Track, String>,
    },
    UpdateChecked {
        silent: bool,
        result: Result<Option<crate::updater::UpdateInfo>, String>,
    },
    UpdateInstalled(Result<(), String>),
    VkSynced {
        token: String,
        result: Result<crate::vk::VkCache, String>,
    },
    VkTrackReady {
        key: String,
        result: Result<Track, String>,
    },
    YmSynced {
        token: String,
        result: Result<crate::yandex::YmCache, String>,
    },
    YmWaveLoaded {
        result: Result<(Option<String>, Vec<crate::yandex::YmTrack>), String>,
    },
    YmTrackReady {
        key: String,
        result: Result<Track, String>,
    },
    YmLikeDone {
        track: crate::yandex::YmTrack,
        liked: bool,
        result: Result<(), String>,
    },
    YtmSynced {
        cookie: String,
        result: Result<crate::ytm::YtmCache, String>,
    },
    YtmTrackReady {
        key: String,
        result: Result<Track, String>,
    },
}

pub struct AIzbikApp {
    cfg: AppConfig,
    audio: AudioEngine,
    media_keys: MediaKeyService,
    media_rx: Receiver<MediaKeyCmd>,
    bg_tx: Sender<BgResult>,
    bg_rx: Receiver<BgResult>,

    library: Vec<Track>,
    filtered_indices: Vec<usize>,
    filter_dirty: bool,
    queue: Vec<PathBuf>,
    history: Vec<PathBuf>,
    current_path: Option<PathBuf>,
    current_duration: f64,
    last_reported_playing: bool,
    last_mpris_sync: Instant,

    cover_tex: Option<TextureHandle>,
    cover_stats: Option<CoverStats>,
    waveform: Vec<f32>,
    lyrics: TrackLyrics,
    lyrics_loading: bool,

    cur_pal: SkinPalette,
    last_frame: Instant,
    bg_phase: f32,
    smooth_level: f32,

    view: AppView,
    search_source: SearchSource,
    search_query: String,
    focus_search: bool,
    sc_results: Vec<ScTrack>,
    sc_thumbs: HashMap<u64, TextureHandle>,
    sc_searching: bool,
    sc_loading_id: Option<u64>,
    sc_error: Option<String>,
    sc_last_query: String,
    sc_debounce: Option<(String, Instant)>,
    only_favorites: bool,
    sort_order: SortOrder,
    scanning: bool,
    new_playlist_name: String,
    selected_playlist: Option<usize>,
    last_lyric_idx: Option<usize>,

    update_available: Option<crate::updater::UpdateInfo>,
    update_checking: bool,
    update_installing: bool,
    update_status: Option<String>,
    update_dismissed: bool,

    vk_token_input: String,
    vk_cache: crate::vk::VkCache,
    vk_syncing: bool,
    vk_error: Option<String>,
    vk_resolving_key: Option<String>,
    vk_tab_active: bool,
    vk_playlist_idx: Option<usize>,

    ym_token_input: String,
    ym_cache: crate::yandex::YmCache,
    ym_syncing: bool,
    ym_wave_loading: bool,
    ym_error: Option<String>,
    ym_resolving_key: Option<String>,
    ym_tab_active: bool,
    ym_section: Option<usize>,
    ym_wave_active: bool,
    ym_wave_idx: Option<usize>,
    ym_wave_skips: u8,
    ym_pending_wave_start: bool,
    ym_pending_show_player: bool,
    ym_current_track: Option<crate::yandex::YmTrack>,

    ytm_token_input: String,
    ytm_cache: crate::ytm::YtmCache,
    ytm_syncing: bool,
    ytm_error: Option<String>,
    ytm_resolving_key: Option<String>,
    ytm_tab_active: bool,
    ytm_playlist_idx: Option<usize>,

    toast: Option<(String, Instant)>,
    last_save: Instant,
    config_dirty: bool,
    rng_state: u64,
}

impl AIzbikApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let cfg = library::load_config();
        let lib_cache = library::load_library_cache();

        let audio = AudioEngine::new(
            if cfg.muted { 0.0 } else { cfg.volume },
            cfg.speed,
            cfg.eq.clone(),
        );
        let (media_tx, media_rx) = unbounded();
        #[cfg(target_os = "windows")]
        let hwnd = {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            cc.window_handle().ok().and_then(|h| match h.as_raw() {
                RawWindowHandle::Win32(w) => Some(w.hwnd.get() as *mut std::ffi::c_void),
                _ => None,
            })
        };
        #[cfg(not(target_os = "windows"))]
        let hwnd: Option<*mut std::ffi::c_void> = {
            let _ = cc;
            None
        };
        let media_keys = MediaKeyService::new(media_tx, hwnd);
        let (bg_tx, bg_rx) = unbounded();

        let initial_pal = palette_for(cfg.skin, None, cfg.yandex_theme, cfg.dynamic_bg);
        let initial_queue: Vec<PathBuf> = lib_cache.iter().map(|t| t.path.clone()).collect();
        let toast = if !audio.has_output() {
            Some(("Не найдено аудиоустройство вывода".to_string(), Instant::now()))
        } else {
            None
        };

        let mut app = Self {
            cfg,
            audio,
            media_keys,
            media_rx,
            bg_tx,
            bg_rx,
            library: lib_cache,
            filtered_indices: Vec::new(),
            filter_dirty: true,
            queue: initial_queue,
            history: Vec::new(),
            current_path: None,
            current_duration: 0.0,
            last_reported_playing: false,
            last_mpris_sync: Instant::now(),
            cover_tex: None,
            cover_stats: None,
            waveform: Vec::new(),
            lyrics: TrackLyrics::default(),
            lyrics_loading: false,
            cur_pal: initial_pal,
            last_frame: Instant::now(),
            bg_phase: 0.0,
            smooth_level: 0.0,
            view: AppView::Player,
            search_source: SearchSource::Auto,
            search_query: String::new(),
            focus_search: false,
            sc_results: Vec::new(),
            sc_thumbs: HashMap::new(),
            sc_searching: false,
            sc_loading_id: None,
            sc_error: None,
            sc_last_query: String::new(),
            sc_debounce: None,
            only_favorites: false,
            sort_order: SortOrder::ArtistTitle,
            scanning: false,
            new_playlist_name: String::new(),
            selected_playlist: None,
            last_lyric_idx: None,
            update_available: None,
            update_checking: false,
            update_installing: false,
            update_status: None,
            update_dismissed: false,
            vk_token_input: String::new(),
            vk_cache: crate::vk::load_cache(),
            vk_syncing: false,
            vk_error: None,
            vk_resolving_key: None,
            vk_tab_active: false,
            vk_playlist_idx: None,
            ym_token_input: String::new(),
            ym_cache: crate::yandex::load_cache(),
            ym_syncing: false,
            ym_wave_loading: false,
            ym_error: None,
            ym_resolving_key: None,
            ym_tab_active: false,
            ym_section: None,
            ym_wave_active: false,
            ym_wave_idx: None,
            ym_wave_skips: 0,
            ym_pending_wave_start: false,
            ym_pending_show_player: false,
            ym_current_track: None,
            ytm_token_input: String::new(),
            ytm_cache: crate::ytm::load_cache(),
            ytm_syncing: false,
            ytm_error: None,
            ytm_resolving_key: None,
            ytm_tab_active: false,
            ytm_playlist_idx: None,
            toast,
            last_save: Instant::now(),
            config_dirty: false,
            rng_state: 0x9E37_79B9_7F4A_7C15,
        };

        app.rebuild_filter();

        if let Some(last) = app.cfg.last_track.clone()
            && last.exists()
        {
            app.load_track(last, false);
        }

        if app.library.is_empty() && !app.cfg.folders.is_empty() {
            app.trigger_rescan();
        }

        app.start_update_check(true);

        app
    }

    fn start_vk_sync(&mut self, raw_or_token: String, user_agent: Option<String>) {
        if self.vk_syncing {
            return;
        }
        let Some((token, parsed_ua)) = crate::vk::extract_session(&raw_or_token) else {
            self.vk_error = Some("Не нашёл remixsid (вставь cURL или Cookie)".to_string());
            return;
        };
        let ua = user_agent
            .or(parsed_ua)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.vk_cache.user_agent.clone());
        self.vk_syncing = true;
        self.vk_error = None;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::vk::sync_account(&token, &ua);
            let _ = tx.send(BgResult::VkSynced { token, result });
        });
    }

    fn start_vk_play(&mut self, vt: crate::vk::VkTrack) {
        // Fast path: exact cached VK MP3
        if let Some(p) = crate::vk::cached_track_path(&vt)
            && self.library.iter().any(|t| t.path == p)
        {
            self.load_track(p, true);
            self.view = AppView::Player;
            return;
        }

        let key = vt.key();
        self.vk_resolving_key = Some(key.clone());
        let cookie = self.cfg.vk_token.clone().unwrap_or_default();
        let ua = self.vk_cache.user_agent.clone();
        let uid = self.vk_cache.user_id;
        let source = self.cfg.online_source;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::vk::resolve_and_download(&vt, &cookie, &ua, uid, source);
            let _ = tx.send(BgResult::VkTrackReady { key, result });
        });
    }

    fn start_ym_sync(&mut self, raw_or_token: String) {
        if self.ym_syncing {
            return;
        }
        let Some(token) = crate::yandex::extract_token(&raw_or_token) else {
            self.ym_error = Some("Не нашёл access_token в вставленной строке".to_string());
            return;
        };
        self.ym_syncing = true;
        self.ym_error = None;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::yandex::sync_account(&token);
            let _ = tx.send(BgResult::YmSynced { token, result });
        });
    }

    fn start_ym_wave_more(&mut self) {
        if self.ym_wave_loading {
            return;
        }
        let Some(token) = self.cfg.yandex_token.clone() else {
            return;
        };
        let last_id = self.ym_cache.wave.last().map(|t| t.rotor_id());
        let seen_ids: std::collections::HashSet<String> =
            self.ym_cache.wave.iter().map(|t| t.id.clone()).collect();
        self.ym_wave_loading = true;
        self.ym_error = None;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let mut result = crate::yandex::fetch_wave(&token, last_id.as_deref());
            if let Ok((_, ref tracks)) = result {
                let fresh_count = tracks.iter().filter(|t| !seen_ids.contains(&t.id)).count();
                if fresh_count == 0 && last_id.is_some() {
                    result = crate::yandex::fetch_wave(&token, None);
                }
            }
            let _ = tx.send(BgResult::YmWaveLoaded { result });
        });
    }

    fn maybe_prefetch_wave(&mut self) {
        let len = self.ym_cache.wave.len();
        let cur = self.ym_wave_idx.unwrap_or(0);
        if len == 0 || len.saturating_sub(cur) <= 4 {
            self.start_ym_wave_more();
        }
    }

    fn play_wave_at(&mut self, idx: usize, show_player: bool) {
        let Some(yt) = self.ym_cache.wave.get(idx).cloned() else {
            self.ym_wave_active = true;
            self.ym_pending_wave_start = true;
            self.start_ym_wave_more();
            return;
        };
        self.ym_wave_active = true;
        self.ym_wave_idx = Some(idx);
        self.ym_pending_wave_start = false;
        self.maybe_prefetch_wave();
        self.start_ym_play(yt, true, show_player);
    }

    fn advance_wave(&mut self, natural_end: bool) {
        if let (Some(token), Some(cur)) = (
            self.cfg.yandex_token.as_deref(),
            self.ym_current_track.as_ref(),
        ) {
            let kind = if natural_end { "trackFinished" } else { "skip" };
            crate::yandex::send_wave_feedback(
                token,
                self.ym_cache.wave_batch_id.as_deref(),
                &cur.rotor_id(),
                kind,
            );
        }
        let next_idx = self.ym_wave_idx.map(|i| i + 1).unwrap_or(0);
        self.play_wave_at(next_idx, false);
    }

    fn toggle_ym_like(&mut self, yt: crate::yandex::YmTrack) {
        let Some(token) = self.cfg.yandex_token.clone() else {
            self.show_toast("Сначала войди в Яндекс Музыку");
            return;
        };
        let uid = self.ym_cache.user_id;
        if uid <= 0 {
            self.show_toast("Обнови аккаунт Яндекс Музыки");
            return;
        }
        let already = self.ym_cache.likes.iter().any(|l| l.id == yt.id);
        let new_liked = !already;
        if new_liked {
            self.ym_cache.likes.insert(0, yt.clone());
        } else {
            self.ym_cache.likes.retain(|l| l.id != yt.id);
        }
        crate::yandex::save_cache(&self.ym_cache);
        if self.ym_wave_active {
            crate::yandex::send_wave_feedback(
                &token,
                self.ym_cache.wave_batch_id.as_deref(),
                &yt.rotor_id(),
                if new_liked { "like" } else { "unlike" },
            );
        }
        let rotor_id = yt.rotor_id();
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::yandex::set_track_liked(&token, uid, &rotor_id, new_liked);
            let _ = tx.send(BgResult::YmLikeDone {
                track: yt,
                liked: new_liked,
                result,
            });
        });
    }

    fn start_ym_play(&mut self, yt: crate::yandex::YmTrack, from_wave: bool, show_player: bool) {
        if from_wave {
            if let Some(pos) = self.ym_cache.wave.iter().position(|w| w.id == yt.id) {
                self.ym_wave_idx = Some(pos);
            }
            self.ym_wave_active = true;
            self.maybe_prefetch_wave();
            if let Some(token) = self.cfg.yandex_token.as_deref() {
                crate::yandex::send_wave_feedback(
                    token,
                    self.ym_cache.wave_batch_id.as_deref(),
                    &yt.rotor_id(),
                    "trackStarted",
                );
            }
        } else {
            self.ym_wave_active = false;
            self.ym_pending_wave_start = false;
        }
        self.ym_current_track = Some(yt.clone());
        self.ym_pending_show_player = show_player;

        // Fast path: exact cached Yandex file already registered in library
        if let Some(p) = crate::yandex::cached_track_path(&yt)
            && self.library.iter().any(|t| t.path == p)
        {
            self.ym_wave_skips = 0;
            self.load_track(p, true);
            if show_player {
                self.view = AppView::Player;
            }
            return;
        }

        let key = yt.key();
        self.ym_resolving_key = Some(key.clone());
        let token = self.cfg.yandex_token.clone().unwrap_or_default();
        let source = self.cfg.online_source;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::yandex::resolve_and_download(&yt, &token, source);
            let _ = tx.send(BgResult::YmTrackReady { key, result });
        });
    }

    fn start_ytm_sync(&mut self, raw_or_cookie: String, user_agent: Option<String>) {
        if self.ytm_syncing {
            return;
        }
        let Some((cookie, parsed_ua)) = crate::ytm::extract_session(&raw_or_cookie) else {
            self.ytm_error =
                Some("Не нашёл SAPISID / __Secure-3PAPISID (вставь cURL или Cookie)".to_string());
            return;
        };
        let ua = user_agent
            .or(parsed_ua)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.ytm_cache.user_agent.clone());
        self.ytm_syncing = true;
        self.ytm_error = None;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::ytm::sync_account(&cookie, &ua);
            let _ = tx.send(BgResult::YtmSynced { cookie, result });
        });
    }

    fn start_ytm_play(&mut self, yt: crate::ytm::YtmTrack) {
        self.ym_wave_active = false;
        self.ym_current_track = None;
        if let Some(p) = crate::ytm::cached_track_path(&yt)
            && self.library.iter().any(|t| t.path == p)
        {
            self.load_track(p, true);
            self.view = AppView::Player;
            return;
        }
        let key = yt.key();
        self.ytm_resolving_key = Some(key.clone());
        let source = self.cfg.online_source;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::ytm::resolve_and_download(&yt, source);
            let _ = tx.send(BgResult::YtmTrackReady { key, result });
        });
    }

    fn start_update_check(&mut self, silent: bool) {
        if self.update_checking || self.update_installing {
            return;
        }
        self.update_checking = true;
        if !silent {
            self.update_status = Some("Проверяю обновления...".to_string());
        }
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::updater::check_for_update(!silent);
            let _ = tx.send(BgResult::UpdateChecked { silent, result });
        });
    }

    fn start_update_install(&mut self) {
        if self.update_installing {
            return;
        }
        let Some(info) = self.update_available.clone() else {
            return;
        };
        self.update_installing = true;
        self.update_status = Some(format!("Скачиваю v{}...", info.version));
        self.show_toast(format!("Скачиваю обновление v{}...", info.version));
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = crate::updater::download_and_install(&info);
            let _ = tx.send(BgResult::UpdateInstalled(result));
        });
    }

    fn show_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    fn current_track(&self) -> Option<&Track> {
        let p = self.current_path.as_ref()?;
        self.library.iter().find(|t| &t.path == p)
    }

    fn rebuild_filter(&mut self) {
        let q = self.search_query.trim().to_lowercase();
        let mut idxs: Vec<usize> = self
            .library
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if self.only_favorites && !self.cfg.favorites.contains(&t.path) {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                t.display_title().to_lowercase().contains(&q)
                    || t.display_artist().to_lowercase().contains(&q)
                    || t.album.to_lowercase().contains(&q)
            })
            .map(|(i, _)| i)
            .collect();

        match self.sort_order {
            SortOrder::ArtistTitle => idxs.sort_by(|&a, &b| {
                let ta = &self.library[a];
                let tb = &self.library[b];
                ta.display_artist()
                    .to_lowercase()
                    .cmp(&tb.display_artist().to_lowercase())
                    .then_with(|| {
                        ta.display_title()
                            .to_lowercase()
                            .cmp(&tb.display_title().to_lowercase())
                    })
            }),
            SortOrder::Title => idxs.sort_by(|&a, &b| {
                self.library[a]
                    .display_title()
                    .to_lowercase()
                    .cmp(&self.library[b].display_title().to_lowercase())
            }),
            SortOrder::Album => idxs.sort_by(|&a, &b| {
                self.library[a]
                    .album
                    .to_lowercase()
                    .cmp(&self.library[b].album.to_lowercase())
                    .then_with(|| {
                        self.library[a]
                            .display_title()
                            .to_lowercase()
                            .cmp(&self.library[b].display_title().to_lowercase())
                    })
            }),
            SortOrder::Duration => {
                idxs.sort_by(|&a, &b| self.library[b].duration_sec.cmp(&self.library[a].duration_sec))
            }
            SortOrder::Recent => idxs.sort_by(|&a, &b| self.library[a].path.cmp(&self.library[b].path)),
        }

        self.filtered_indices = idxs;
        self.filter_dirty = false;
    }

    fn trigger_rescan(&mut self) {
        if self.scanning {
            return;
        }
        let mut folders = self.cfg.folders.clone();
        let default_dir = library::music_dir();
        if !folders.contains(&default_dir) {
            folders.push(default_dir);
        }
        self.scanning = true;
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let tracks = library::scan_paths(&folders);
            let _ = tx.send(BgResult::ScanDone(tracks));
        });
    }

    fn add_folder_dialog(&mut self) {
        #[cfg(not(target_os = "android"))]
        {
            let tx = self.bg_tx.clone();
            thread::spawn(move || {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    let _ = tx.send(BgResult::FolderPicked(folder));
                }
            });
        }
        #[cfg(target_os = "android")]
        {
            let sys_music = PathBuf::from("/storage/emulated/0/Music");
            if !self.cfg.folders.contains(&sys_music) && sys_music.exists() {
                self.cfg.folders.push(sys_music);
                self.config_dirty = true;
            }
            self.trigger_rescan();
            self.show_toast("Сканирую /Music...");
        }
    }

    fn add_files_dialog(&mut self) {
        #[cfg(not(target_os = "android"))]
        {
            let tx = self.bg_tx.clone();
            thread::spawn(move || {
                if let Some(files) = rfd::FileDialog::new()
                    .add_filter(
                        "Аудио",
                        &["mp3", "flac", "ogg", "opus", "wav", "m4a", "aac", "alac"],
                    )
                    .pick_files()
                {
                    let _ = tx.send(BgResult::FilesPicked(files));
                }
            });
        }
        #[cfg(target_os = "android")]
        {
            self.trigger_rescan();
        }
    }

    fn start_sc_search(&mut self, query: String) {
        use crate::model::OnlineSource;
        use std::sync::atomic::{AtomicBool, Ordering};
        static SC_FAILED_ONCE: AtomicBool = AtomicBool::new(false);

        let q = query.trim().to_string();
        if q.is_empty() {
            return;
        }
        self.sc_debounce = None;
        self.sc_last_query = q.clone();
        self.sc_searching = true;
        self.sc_error = None;
        let mode = match self.search_source {
            SearchSource::Hitmo => OnlineSource::Hitmo,
            SearchSource::SoundCloud => OnlineSource::SoundCloud,
            SearchSource::Auto | SearchSource::Local => self.cfg.online_source,
        };
        let tx = self.bg_tx.clone();
        thread::spawn(move || {
            let result = match mode {
                OnlineSource::Hitmo => crate::hitmo::search(&q, 25),
                OnlineSource::SoundCloud => {
                    SC_FAILED_ONCE.store(false, Ordering::Relaxed);
                    soundcloud::search_tracks(&q)
                }
                OnlineSource::Auto => {
                    if SC_FAILED_ONCE.load(Ordering::Relaxed) {
                        crate::hitmo::search(&q, 25)
                    } else {
                        match soundcloud::search_tracks(&q) {
                            Ok(list) => Ok(list),
                            Err(_) => {
                                SC_FAILED_ONCE.store(true, Ordering::Relaxed);
                                crate::hitmo::search(&q, 25)
                            }
                        }
                    }
                }
            };
            let _ = tx.send(BgResult::ScSearchDone { query: q, result });
        });
    }

    fn ingest_paths(&mut self, paths: Vec<PathBuf>, auto_play_first: bool) {
        let mut first_new: Option<PathBuf> = None;
        let scanned = library::scan_paths(&paths);
        for track in scanned {
            if first_new.is_none() {
                first_new = Some(track.path.clone());
            }
            if !self.library.iter().any(|t| t.path == track.path) {
                self.queue.push(track.path.clone());
                self.library.push(track);
            }
        }
        if !self.library.is_empty() {
            self.filter_dirty = true;
            let lib_clone = self.library.clone();
            thread::spawn(move || library::save_library_cache(&lib_clone));
        }
        if auto_play_first
            && let Some(p) = first_new
        {
            self.load_track(p, true);
        }
    }

    fn load_track(&mut self, path: PathBuf, auto_play: bool) {
        if !path.exists() {
            self.show_toast("Файл не найден");
            return;
        }
        if let Some(prev) = self.current_path.as_ref()
            && prev != &path
        {
            self.history.push(prev.clone());
            if self.history.len() > 200 {
                self.history.remove(0);
            }
        }

        if !self.library.iter().any(|t| t.path == path) {
            let meta = library::read_track_metadata(&path);
            self.library.push(meta);
            self.filter_dirty = true;
        }
        if !self.queue.contains(&path) {
            self.queue.push(path.clone());
        }

        self.current_path = Some(path.clone());
        self.cfg.last_track = Some(path.clone());
        self.config_dirty = true;

        self.current_duration = self
            .current_track()
            .map(|t| t.duration_sec as f64)
            .unwrap_or(0.0);
        self.cover_tex = None;
        self.cover_stats = None;
        self.waveform.clear();
        self.lyrics = TrackLyrics::default();
        self.lyrics_loading = true;
        self.last_lyric_idx = None;

        self.audio.send(AudioCmd::Load {
            path: path.clone(),
            auto_play,
        });

        let track_clone = self
            .current_path
            .as_ref()
            .and_then(|p| self.library.iter().find(|t| &t.path == p))
            .cloned();
        if let Some(ref track) = track_clone {
            self.media_keys.set_metadata(track);
        }
        self.media_keys.set_playback(auto_play, true, 0.0);

        let tx_cov = self.bg_tx.clone();
        let p_cov = path.clone();
        thread::spawn(move || {
            let img = library::load_cover_image(&p_cov);
            let (color_img, stats) = match img {
                Some(rgba) => {
                    let st = cover_stats(&rgba);
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let pixels = rgba.into_raw();
                    (
                        Some(ColorImage::from_rgba_unmultiplied(size, &pixels)),
                        Some(st),
                    )
                }
                None => (None, None),
            };
            let _ = tx_cov.send(BgResult::CoverLoaded {
                path: p_cov,
                image: color_img,
                stats,
            });
        });

        // Background lyrics loader: local .lrc/.txt/tag first, then automatic LRCLIB online lookup!
        let tx_lyr = self.bg_tx.clone();
        let p_lyr = path.clone();
        thread::spawn(move || {
            let mut lyr = library::load_lyrics(&p_lyr);
            if lyr.is_empty()
                && let Some(tr) = track_clone
            {
                lyr = lyrics::fetch_online_lyrics(&tr);
            }
            let _ = tx_lyr.send(BgResult::LyricsLoaded {
                path: p_lyr,
                lyrics: lyr,
            });
        });

        let tx_wf = self.bg_tx.clone();
        let p_wf = path;
        thread::spawn(move || {
            if let Some(peaks) = compute_waveform(&p_wf, 84) {
                let _ = tx_wf.send(BgResult::WaveformLoaded { path: p_wf, peaks });
            }
        });
    }

    fn toggle_play(&mut self) {
        if self.current_path.is_none() {
            if let Some(first) = self.queue.first().cloned() {
                self.load_track(first, true);
            } else if let Some(&idx) = self.filtered_indices.first() {
                let p = self.library[idx].path.clone();
                self.load_track(p, true);
            }
            return;
        }
        if self.audio.is_playing() {
            self.audio.send(AudioCmd::Pause);
        } else {
            self.audio.send(AudioCmd::Play);
        }
    }

    fn next_rand(&mut self, max: usize) -> usize {
        if max <= 1 {
            return 0;
        }
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        (x as usize) % max
    }

    fn play_next(&mut self, auto_advance: bool) {
        if auto_advance
            && self.cfg.repeat == RepeatMode::One
            && self.current_path.is_some()
        {
            self.audio.send(AudioCmd::Seek(0.0));
            self.audio.send(AudioCmd::Play);
            self.media_keys.set_playback(true, true, 0.0);
            return;
        }
        if self.ym_wave_active {
            self.advance_wave(auto_advance);
            return;
        }
        if self.queue.is_empty() {
            return;
        }

        if self.cfg.shuffle && self.queue.len() > 1 {
            let mut idx = self.next_rand(self.queue.len());
            if self.current_path.as_ref() == Some(&self.queue[idx]) {
                idx = (idx + 1) % self.queue.len();
            }
            let p = self.queue[idx].clone();
            self.load_track(p, true);
            return;
        }

        let cur_idx = self
            .current_path
            .as_ref()
            .and_then(|p| self.queue.iter().position(|q| q == p));
        match cur_idx {
            Some(i) if i + 1 < self.queue.len() => {
                let p = self.queue[i + 1].clone();
                self.load_track(p, true);
            }
            Some(_) | None => {
                if self.cfg.repeat == RepeatMode::All || !auto_advance {
                    let p = self.queue[0].clone();
                    self.load_track(p, true);
                } else {
                    self.audio.send(AudioCmd::Pause);
                }
            }
        }
    }

    fn play_prev(&mut self) {
        if self.audio.position_sec() > 3.0 {
            self.audio.send(AudioCmd::Seek(0.0));
            return;
        }
        if self.ym_wave_active {
            match self.ym_wave_idx {
                Some(i) if i > 0 => self.play_wave_at(i - 1, false),
                _ => self.audio.send(AudioCmd::Seek(0.0)),
            }
            return;
        }
        if self.cfg.shuffle
            && let Some(prev) = self.history.pop()
            && prev.exists()
        {
            self.load_track(prev, true);
            return;
        }
        if self.queue.is_empty() {
            return;
        }
        let cur_idx = self
            .current_path
            .as_ref()
            .and_then(|p| self.queue.iter().position(|q| q == p));
        let prev_idx = match cur_idx {
            Some(0) | None => self.queue.len() - 1,
            Some(i) => i - 1,
        };
        let p = self.queue[prev_idx].clone();
        self.load_track(p, true);
    }

    fn toggle_favorite(&mut self, path: &Path) {
        let added = if let Some(pos) = self.cfg.favorites.iter().position(|p| p == path) {
            self.cfg.favorites.remove(pos);
            self.show_toast("Убрано из Избранного");
            false
        } else {
            self.cfg.favorites.push(path.to_path_buf());
            self.show_toast("Добавлено в Избранное");
            true
        };
        if self.current_path.as_deref() == Some(path)
            && self.cfg.yandex_token.is_some()
            && let Some(ym) = self.ym_current_track.clone()
        {
            let already_ym = self.ym_cache.likes.iter().any(|l| l.id == ym.id);
            if added != already_ym {
                self.toggle_ym_like(ym);
            }
        }
        self.config_dirty = true;
        if self.only_favorites {
            self.filter_dirty = true;
        }
    }

    fn apply_volume(&mut self, vol: f32) {
        self.cfg.volume = vol.clamp(0.0, 1.0);
        self.cfg.muted = self.cfg.volume < 0.001;
        self.audio
            .send(AudioCmd::SetVolume(if self.cfg.muted { 0.0 } else { self.cfg.volume }));
        self.config_dirty = true;
    }

    fn toggle_mute(&mut self) {
        self.cfg.muted = !self.cfg.muted;
        self.audio
            .send(AudioCmd::SetVolume(if self.cfg.muted { 0.0 } else { self.cfg.volume }));
        self.config_dirty = true;
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        self.audio.check_and_recover_stream();
        while let Ok(ev) = self.audio.event_rx.try_recv() {
            match ev {
                AudioEvent::Loaded {
                    path,
                    duration_sec,
                    sample_rate,
                } => {
                    if self.current_path.as_ref() == Some(&path) {
                        if duration_sec > 0.0 {
                            self.current_duration = duration_sec;
                        }
                        if let Some(t) = self.library.iter_mut().find(|t| t.path == path) {
                            if duration_sec > 0.0 && t.duration_sec == 0 {
                                t.duration_sec = duration_sec.round() as u64;
                            }
                            if t.sample_rate.is_none() {
                                t.sample_rate = Some(sample_rate);
                            }
                        }
                        if let Some(track) = self
                            .current_path
                            .as_ref()
                            .and_then(|p| self.library.iter().find(|t| &t.path == p))
                        {
                            self.media_keys.set_metadata(track);
                        }
                    }
                }
                AudioEvent::Ended(path) => {
                    if self.current_path.as_ref() == Some(&path) {
                        let pos = self.audio.position_sec();
                        if pos >= 1.0 || self.current_duration <= 5.0 {
                            self.play_next(true);
                        }
                    }
                }
                AudioEvent::Error(msg) => {
                    self.show_toast(msg);
                }
            }
        }

        while let Ok(cmd) = self.media_rx.try_recv() {
            match cmd {
                MediaKeyCmd::Toggle => self.toggle_play(),
                MediaKeyCmd::Play => self.audio.send(AudioCmd::Play),
                MediaKeyCmd::Pause => self.audio.send(AudioCmd::Pause),
                MediaKeyCmd::Stop => self.audio.send(AudioCmd::Stop),
                MediaKeyCmd::Next => self.play_next(false),
                MediaKeyCmd::Prev => self.play_prev(),
                MediaKeyCmd::SeekTo(sec) => self.audio.send(AudioCmd::Seek(sec)),
                MediaKeyCmd::SeekBy(delta) => {
                    let pos = self.audio.position_sec() + delta;
                    self.audio.send(AudioCmd::Seek(pos.max(0.0)));
                }
            }
        }

        while let Ok(res) = self.bg_rx.try_recv() {
            match res {
                BgResult::ScanDone(tracks) => {
                    self.scanning = false;
                    let count = tracks.len();
                    self.library = tracks;
                    self.filter_dirty = true;
                    if self.queue.is_empty() {
                        self.queue = self.library.iter().map(|t| t.path.clone()).collect();
                    }
                    let lib_clone = self.library.clone();
                    thread::spawn(move || library::save_library_cache(&lib_clone));
                    self.show_toast(format!("Найдено треков: {count}"));
                }
                BgResult::FolderPicked(folder) => {
                    if !self.cfg.folders.contains(&folder) {
                        self.cfg.folders.push(folder);
                        self.config_dirty = true;
                    }
                    self.trigger_rescan();
                    self.view = AppView::Search;
                    self.search_source = SearchSource::Local;
                }
                BgResult::FilesPicked(files) => {
                    self.ingest_paths(files, true);
                }
                BgResult::CoverLoaded { path, image, stats } => {
                    if self.current_path.as_ref() == Some(&path) {
                        self.cover_stats = stats;
                        self.cover_tex = image.map(|ci| {
                            ctx.load_texture(
                                format!("cover_{}", path.display()),
                                ci,
                                TextureOptions::LINEAR,
                            )
                        });
                    }
                }
                BgResult::WaveformLoaded { path, peaks } => {
                    if self.current_path.as_ref() == Some(&path) {
                        self.waveform = peaks;
                    }
                }
                BgResult::LyricsLoaded { path, lyrics } => {
                    if self.current_path.as_ref() == Some(&path) {
                        self.lyrics = lyrics;
                        self.lyrics_loading = false;
                    }
                }
                BgResult::ScSearchDone { query, result } => {
                    if query == self.sc_last_query {
                        self.sc_searching = false;
                        match result {
                            Ok(tracks) => {
                                self.sc_error = None;
                                // Kick off lightweight thumbnail downloads
                                for sc in tracks.iter().take(20) {
                                    if !self.sc_thumbs.contains_key(&sc.id)
                                        && let Some(url) = sc.artwork_small.clone()
                                    {
                                        let id = sc.id;
                                        let tx = self.bg_tx.clone();
                                        thread::spawn(move || {
                                            if let Some(bytes) = soundcloud::fetch_image_bytes(&url)
                                                && let Ok(img) = image::load_from_memory(&bytes)
                                            {
                                                let rgba = img.thumbnail(96, 96).to_rgba8();
                                                let sz = [rgba.width() as usize, rgba.height() as usize];
                                                let ci = ColorImage::from_rgba_unmultiplied(sz, &rgba.into_raw());
                                                let _ = tx.send(BgResult::ScThumbLoaded { id, image: ci });
                                            }
                                        });
                                    }
                                }
                                self.sc_results = tracks;
                            }
                            Err(err) => {
                                self.sc_results.clear();
                                self.sc_error = Some(err);
                            }
                        }
                    }
                }
                BgResult::ScThumbLoaded { id, image } => {
                    let tex = ctx.load_texture(format!("sc_thumb_{id}"), image, TextureOptions::LINEAR);
                    self.sc_thumbs.insert(id, tex);
                }
                BgResult::ScTrackReady { id, result } => {
                    if self.sc_loading_id == Some(id) {
                        self.sc_loading_id = None;
                    }
                    match result {
                        Ok(track) => {
                            let path = track.path.clone();
                            if let Some(existing) = self.library.iter_mut().find(|t| t.path == path) {
                                *existing = track;
                            } else {
                                self.library.push(track);
                            }
                            self.filter_dirty = true;
                            let lib_clone = self.library.clone();
                            thread::spawn(move || library::save_library_cache(&lib_clone));
                            self.load_track(path, true);
                            self.view = AppView::Player;
                        }
                        Err(err) => {
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::UpdateChecked { silent, result } => {
                    self.update_checking = false;
                    match result {
                        Ok(Some(info)) => {
                            let label = if info.is_rebuild {
                                format!("Доступна пересборка v{}", info.version)
                            } else {
                                format!("Доступна v{}", info.version)
                            };
                            self.update_status = Some(label);
                            self.update_dismissed = false;
                            self.update_available = Some(info);
                        }
                        Ok(None) => {
                            self.update_available = None;
                            if !silent {
                                self.update_status = Some("Установлена последняя версия".to_string());
                                self.show_toast("Установлена последняя версия");
                            }
                        }
                        Err(err) => {
                            if !silent {
                                self.update_status = Some(err.clone());
                                self.show_toast(err);
                            }
                        }
                    }
                }
                BgResult::UpdateInstalled(result) => {
                    self.update_installing = false;
                    match result {
                        Ok(()) => {
                            self.cfg.last_position_sec = self.audio.position_sec();
                            library::save_config(&self.cfg);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(err) => {
                            self.update_status = Some(err.clone());
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::VkSynced { token, result } => {
                    self.vk_syncing = false;
                    match result {
                        Ok(cache) => {
                            let msg = format!(
                                "VK: {} · {} тр. · {} плейл.",
                                cache.user_name,
                                cache.tracks.len(),
                                cache.playlists.len()
                            );
                            self.cfg.vk_token = Some(token);
                            self.cfg.vk_user_name = Some(cache.user_name.clone());
                            self.vk_token_input.clear();
                            self.vk_cache = cache;
                            self.vk_error = None;
                            self.config_dirty = true;
                            self.show_toast(msg);
                        }
                        Err(err) => {
                            self.vk_error = Some(err.clone());
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::VkTrackReady { key, result } => {
                    if self.vk_resolving_key.as_deref() == Some(key.as_str()) {
                        self.vk_resolving_key = None;
                    }
                    match result {
                        Ok(track) => {
                            let path = track.path.clone();
                            if let Some(existing) = self.library.iter_mut().find(|t| t.path == path) {
                                *existing = track;
                            } else {
                                self.library.push(track);
                            }
                            self.filter_dirty = true;
                            let lib_clone = self.library.clone();
                            thread::spawn(move || library::save_library_cache(&lib_clone));
                            self.load_track(path, true);
                            self.view = AppView::Player;
                        }
                        Err(err) => {
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::YmSynced { token, result } => {
                    self.ym_syncing = false;
                    match result {
                        Ok(cache) => {
                            let msg = format!(
                                "Яндекс: {} · {} лайк. · {} плейл.",
                                cache.user_name,
                                cache.likes.len(),
                                cache.playlists.len()
                            );
                            self.cfg.yandex_token = Some(token);
                            self.cfg.yandex_user_name = Some(cache.user_name.clone());
                            self.ym_token_input.clear();
                            self.ym_cache = cache;
                            self.ym_error = None;
                            self.config_dirty = true;
                            self.show_toast(msg);
                        }
                        Err(err) => {
                            self.ym_error = Some(err.clone());
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::YmWaveLoaded { result } => {
                    self.ym_wave_loading = false;
                    match result {
                        Ok((batch_id, new_tracks)) => {
                            if batch_id.is_some() {
                                self.ym_cache.wave_batch_id = batch_id;
                            }
                            let mut added = 0usize;
                            for t in new_tracks {
                                if !self.ym_cache.wave.iter().any(|x| x.id == t.id) {
                                    self.ym_cache.wave.push(t);
                                    added += 1;
                                }
                            }
                            crate::yandex::save_cache(&self.ym_cache);
                            if self.ym_pending_wave_start && added > 0 {
                                let idx = self.ym_wave_idx.map(|i| i + 1).unwrap_or(0);
                                let clamped = idx.min(self.ym_cache.wave.len().saturating_sub(1));
                                self.play_wave_at(clamped, self.ym_pending_show_player);
                            } else {
                                self.ym_pending_wave_start = false;
                                if added > 0 {
                                    self.show_toast(format!("Моя волна: +{added} тр."));
                                } else {
                                    self.show_toast("Новых треков пока нет — попробуй ещё раз");
                                }
                            }
                        }
                        Err(err) => {
                            self.ym_pending_wave_start = false;
                            self.ym_error = Some(err.clone());
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::YmTrackReady { key, result } => {
                    if self.ym_resolving_key.as_deref() == Some(key.as_str()) {
                        self.ym_resolving_key = None;
                    }
                    match result {
                        Ok(track) => {
                            self.ym_wave_skips = 0;
                            let path = track.path.clone();
                            if let Some(existing) = self.library.iter_mut().find(|t| t.path == path)
                            {
                                *existing = track;
                            } else {
                                self.library.push(track);
                            }
                            self.filter_dirty = true;
                            let lib_clone = self.library.clone();
                            thread::spawn(move || library::save_library_cache(&lib_clone));
                            self.load_track(path, true);
                            if self.ym_pending_show_player {
                                self.view = AppView::Player;
                            }
                        }
                        Err(err) => {
                            self.show_toast(err);
                            if self.ym_wave_active && self.ym_wave_skips < 4 {
                                self.ym_wave_skips += 1;
                                self.advance_wave(false);
                            } else {
                                self.ym_wave_skips = 0;
                            }
                        }
                    }
                }
                BgResult::YmLikeDone {
                    track,
                    liked,
                    result,
                } => match result {
                    Ok(()) => {
                        let msg = if liked {
                            "Лайк сохранён в Яндексе"
                        } else {
                            "Убрано из Яндекс Музыки"
                        };
                        self.show_toast(msg);
                    }
                    Err(err) => {
                        // Rollback optimistic change
                        if liked {
                            self.ym_cache.likes.retain(|l| l.id != track.id);
                        } else if !self.ym_cache.likes.iter().any(|l| l.id == track.id) {
                            self.ym_cache.likes.insert(0, track);
                        }
                        crate::yandex::save_cache(&self.ym_cache);
                        self.show_toast(err);
                    }
                },
                BgResult::YtmSynced { cookie, result } => {
                    self.ytm_syncing = false;
                    match result {
                        Ok(cache) => {
                            let msg = format!(
                                "YT Music: {} · {} лайк. · {} плейл.",
                                cache.user_name,
                                cache.likes.len(),
                                cache.playlists.len()
                            );
                            self.cfg.ytm_token = Some(cookie);
                            self.cfg.ytm_user_name = Some(cache.user_name.clone());
                            self.ytm_token_input.clear();
                            self.ytm_cache = cache;
                            self.ytm_error = None;
                            self.config_dirty = true;
                            self.show_toast(msg);
                        }
                        Err(err) => {
                            self.ytm_error = Some(err.clone());
                            self.show_toast(err);
                        }
                    }
                }
                BgResult::YtmTrackReady { key, result } => {
                    if self.ytm_resolving_key.as_deref() == Some(key.as_str()) {
                        self.ytm_resolving_key = None;
                    }
                    match result {
                        Ok(track) => {
                            let path = track.path.clone();
                            if let Some(existing) = self.library.iter_mut().find(|t| t.path == path)
                            {
                                *existing = track;
                            } else {
                                self.library.push(track);
                            }
                            self.filter_dirty = true;
                            let lib_clone = self.library.clone();
                            thread::spawn(move || library::save_library_cache(&lib_clone));
                            self.load_track(path, true);
                            self.view = AppView::Player;
                        }
                        Err(err) => {
                            self.show_toast(err);
                        }
                    }
                }
            }
        }

        let playing = self.audio.is_playing();
        if playing != self.last_reported_playing
            || self.last_mpris_sync.elapsed() > Duration::from_secs(2)
        {
            self.last_reported_playing = playing;
            self.last_mpris_sync = Instant::now();
            self.media_keys.set_playback(
                playing,
                self.current_path.is_some(),
                self.audio.position_sec(),
            );
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if !dropped.is_empty() {
            let paths: Vec<PathBuf> = dropped.into_iter().filter_map(|f| f.path).collect();
            if !paths.is_empty() {
                self.ingest_paths(paths, true);
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) && self.view != AppView::Player {
            self.view = AppView::Player;
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        let mut toggle_play = false;
        let mut next = false;
        let mut prev = false;
        let mut vol_delta = 0.0f32;
        let mut mute = false;
        let mut shuffle = false;
        let mut repeat = false;
        let mut go_view: Option<AppView> = None;
        let mut focus_search = false;

        ctx.input(|i| {
            if i.key_pressed(egui::Key::Space) {
                toggle_play = true;
            }
            if i.key_pressed(egui::Key::ArrowRight) {
                next = true;
            }
            if i.key_pressed(egui::Key::ArrowLeft) {
                prev = true;
            }
            if i.key_pressed(egui::Key::ArrowUp) {
                vol_delta += 0.05;
            }
            if i.key_pressed(egui::Key::ArrowDown) {
                vol_delta -= 0.05;
            }
            if i.key_pressed(egui::Key::M) {
                mute = true;
            }
            if i.key_pressed(egui::Key::S) {
                shuffle = true;
            }
            if i.key_pressed(egui::Key::R) {
                repeat = true;
            }
            if i.key_pressed(egui::Key::L) {
                go_view = Some(AppView::Lyrics);
            }
            if i.key_pressed(egui::Key::Q) {
                go_view = Some(AppView::Queue);
            }
            if i.modifiers.ctrl && i.key_pressed(egui::Key::F) {
                focus_search = true;
            }
        });

        if toggle_play {
            self.toggle_play();
        }
        if next {
            self.play_next(false);
        }
        if prev {
            self.play_prev();
        }
        if vol_delta.abs() > 0.001 {
            self.apply_volume(self.cfg.volume + vol_delta);
        }
        if mute {
            self.toggle_mute();
        }
        if shuffle {
            self.cfg.shuffle = !self.cfg.shuffle;
            self.config_dirty = true;
        }
        if repeat {
            self.cfg.repeat = self.cfg.repeat.next();
            self.config_dirty = true;
        }
        if let Some(v) = go_view {
            self.view = if self.view == v { AppView::Player } else { v };
        }
        if focus_search {
            self.view = AppView::Search;
            self.focus_search = true;
        }
    }

    fn apply_theme_visuals(&self, ctx: &egui::Context, pal: &SkinPalette) {
        let mut visuals = if pal.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        visuals.panel_fill = pal.bg;
        visuals.window_fill = pal.surface;
        visuals.extreme_bg_color = pal.surface;
        visuals.faint_bg_color = pal.card;
        visuals.selection.bg_fill = with_alpha(pal.accent, 0.30);
        visuals.selection.stroke = Stroke::new(1.0, pal.accent);
        visuals.widgets.inactive.bg_fill = pal.pill;
        visuals.widgets.inactive.weak_bg_fill = pal.pill;
        visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
        visuals.widgets.hovered.bg_fill = pal.pill_on;
        visuals.widgets.hovered.weak_bg_fill = pal.pill_on;
        visuals.widgets.active.bg_fill = pal.accent;
        visuals.widgets.active.fg_stroke = Stroke::new(1.0, pal.on_accent);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.stroke);
        visuals.override_text_color = Some(pal.text);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(4);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(4);
        visuals.widgets.active.corner_radius = CornerRadius::same(4);
        ctx.set_visuals(visuals);
    }

    fn handle_player_actions(&mut self, a: PlayerActions) {
        if a.toggle_play {
            self.toggle_play();
        }
        if a.prev {
            self.play_prev();
        }
        if a.next {
            self.play_next(false);
        }
        if let Some(f) = a.seek_frac {
            let target = self.current_duration * f as f64;
            self.audio.send(AudioCmd::Seek(target));
        }
        if let Some(v) = a.set_volume {
            self.apply_volume(v);
        }
        if a.toggle_mute {
            self.toggle_mute();
        }
        if a.toggle_shuffle {
            self.cfg.shuffle = !self.cfg.shuffle;
            self.config_dirty = true;
        }
        if a.cycle_repeat {
            self.cfg.repeat = self.cfg.repeat.next();
            self.config_dirty = true;
        }
        if a.toggle_favorite
            && let Some(p) = self.current_path.clone()
        {
            self.toggle_favorite(&p);
        }
        if a.add_folder {
            self.add_folder_dialog();
        }
        if let Some(v) = a.open_view {
            if v == AppView::Search {
                self.focus_search = true;
            }
            self.view = v;
        }
    }

    fn handle_panel_actions(&mut self, a: PanelActions) {
        if a.back_to_player {
            self.view = AppView::Player;
        }
        if a.toggle_play {
            self.toggle_play();
        }
        if a.prev {
            self.play_prev();
        }
        if a.next {
            self.play_next(false);
        }
        if let Some(p) = a.play_track {
            self.ym_wave_active = false;
            self.ym_current_track = None;
            self.load_track(p, true);
            self.view = AppView::Player;
        }
        if let Some(q) = a.sc_search {
            self.start_sc_search(q);
        }
        if let Some(sc) = a.sc_play {
            self.ym_wave_active = false;
            self.ym_current_track = None;
            let id = sc.id;
            self.sc_loading_id = Some(id);
            let tx = self.bg_tx.clone();
            thread::spawn(move || {
                let result = soundcloud::download_and_cache(&sc);
                let _ = tx.send(BgResult::ScTrackReady { id, result });
            });
        }
        if a.play_favorites && !self.cfg.favorites.is_empty() {
            self.ym_wave_active = false;
            self.ym_current_track = None;
            self.queue = self.cfg.favorites.clone();
            let first = self.queue[0].clone();
            self.load_track(first, true);
            self.view = AppView::Player;
        }
        if let Some(idx) = a.play_from_queue
            && let Some(p) = self.queue.get(idx).cloned()
        {
            self.ym_wave_active = false;
            self.ym_current_track = None;
            self.load_track(p, true);
        }
        if let Some(idx) = a.remove_from_queue
            && idx < self.queue.len()
        {
            self.queue.remove(idx);
        }
        if let Some(idx) = a.move_queue_up
            && idx > 0
            && idx < self.queue.len()
        {
            self.queue.swap(idx, idx - 1);
        }
        if let Some(idx) = a.move_queue_down
            && idx + 1 < self.queue.len()
        {
            self.queue.swap(idx, idx + 1);
        }
        if a.clear_queue {
            self.queue.clear();
            if let Some(cur) = self.current_path.clone() {
                self.queue.push(cur);
            }
        }
        if let Some(p) = a.enqueue_track {
            if !self.queue.contains(&p) {
                self.queue.push(p);
                self.show_toast("Добавлено в очередь");
            } else {
                self.show_toast("Уже в очереди");
            }
        }
        if let Some(p) = a.toggle_favorite {
            self.toggle_favorite(&p);
        }
        if a.add_folder {
            self.add_folder_dialog();
        }
        if a.add_files {
            self.add_files_dialog();
        }
        if a.rescan {
            self.trigger_rescan();
        }
        if let Some(i) = a.remove_folder
            && i < self.cfg.folders.len()
        {
            self.cfg.folders.remove(i);
            self.config_dirty = true;
            self.trigger_rescan();
        }
        if let Some(sec) = a.seek_sec {
            self.audio.send(AudioCmd::Seek(sec));
        }
        if a.eq_changed {
            self.audio.send(AudioCmd::SetEq(self.cfg.eq.clone()));
        }
        if a.speed_changed {
            self.audio.send(AudioCmd::SetSpeed(self.cfg.speed));
        }
        if a.volume_changed {
            let eff = if self.cfg.muted { 0.0 } else { self.cfg.volume };
            self.audio.send(AudioCmd::SetVolume(eff));
        }
        if a.config_changed {
            self.config_dirty = true;
        }
        if let Some(name) = a.create_playlist {
            self.cfg.playlists.push(Playlist {
                name,
                tracks: Vec::new(),
            });
            self.selected_playlist = Some(self.cfg.playlists.len() - 1);
            self.config_dirty = true;
        }
        if let Some(idx) = a.delete_playlist
            && idx < self.cfg.playlists.len()
        {
            self.cfg.playlists.remove(idx);
            self.selected_playlist = None;
            self.config_dirty = true;
        }
        if let Some(idx) = a.add_current_to_playlist
            && let Some(cur) = self.current_path.clone()
            && let Some(pl) = self.cfg.playlists.get_mut(idx)
            && !pl.tracks.contains(&cur)
        {
            pl.tracks.push(cur);
            self.config_dirty = true;
            self.show_toast("Добавлено в плейлист");
        }
        if let Some((pl_idx, t_idx)) = a.remove_from_playlist
            && let Some(pl) = self.cfg.playlists.get_mut(pl_idx)
            && t_idx < pl.tracks.len()
        {
            pl.tracks.remove(t_idx);
            self.config_dirty = true;
        }
        if let Some(idx) = a.play_playlist
            && let Some(pl) = self.cfg.playlists.get(idx)
            && !pl.tracks.is_empty()
        {
            self.ym_wave_active = false;
            self.ym_current_track = None;
            self.queue = pl.tracks.clone();
            let first = self.queue[0].clone();
            self.load_track(first, true);
        }
        if a.check_update {
            self.start_update_check(false);
        }
        if a.install_update {
            self.start_update_install();
        }
        if let Some(raw) = a.vk_connect {
            self.start_vk_sync(raw, None);
        }
        if a.vk_sync {
            if let Some(tok) = self.cfg.vk_token.clone() {
                self.start_vk_sync(tok, None);
            }
        }
        if a.vk_logout {
            self.cfg.vk_token = None;
            self.cfg.vk_user_name = None;
            self.vk_cache = crate::vk::VkCache::default();
            self.vk_error = None;
            self.vk_playlist_idx = None;
            crate::vk::clear_cache();
            self.config_dirty = true;
            self.show_toast("Вышли из VK");
        }
        if let Some(vt) = a.vk_play {
            self.ym_wave_active = false;
            self.ym_current_track = None;
            self.start_vk_play(vt);
        }
        if let Some(raw) = a.ym_connect {
            self.start_ym_sync(raw);
        }
        if a.ym_sync {
            if let Some(tok) = self.cfg.yandex_token.clone() {
                self.start_ym_sync(tok);
            }
        }
        if a.ym_logout {
            self.cfg.yandex_token = None;
            self.cfg.yandex_user_name = None;
            self.ym_cache = crate::yandex::YmCache::default();
            self.ym_error = None;
            self.ym_section = None;
            self.ym_wave_active = false;
            self.ym_wave_idx = None;
            self.ym_current_track = None;
            crate::yandex::clear_cache();
            self.config_dirty = true;
            self.show_toast("Вышли из Яндекс Музыки");
        }
        if a.ym_wave_start {
            let idx = if self.ym_wave_active {
                self.ym_wave_idx.unwrap_or(0)
            } else {
                0
            };
            self.play_wave_at(idx, true);
        }
        if let Some((yt, from_wave)) = a.ym_play {
            self.start_ym_play(yt, from_wave, true);
        }
        if let Some(yt) = a.ym_toggle_like {
            self.toggle_ym_like(yt);
        }
        if let Some(raw) = a.ytm_connect {
            self.start_ytm_sync(raw, None);
        }
        if a.ytm_sync {
            if let Some(tok) = self.cfg.ytm_token.clone() {
                self.start_ytm_sync(tok, None);
            }
        }
        if a.ytm_logout {
            self.cfg.ytm_token = None;
            self.cfg.ytm_user_name = None;
            self.ytm_cache = crate::ytm::YtmCache::default();
            self.ytm_error = None;
            self.ytm_playlist_idx = None;
            crate::ytm::clear_cache();
            self.config_dirty = true;
            self.show_toast("Вышли из YouTube Music");
        }
        if let Some(yt) = a.ytm_play {
            self.start_ytm_play(yt);
        }
        if a.open_settings {
            self.view = AppView::Settings;
        }
    }
}

impl eframe::App for AIzbikApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_events(ctx);
        self.handle_dropped_files(ctx);
        self.handle_shortcuts(ctx);

        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().clamp(0.0, 0.1);
        self.last_frame = now;

        let is_visible = ctx.input(|i| i.focused && !i.viewport().minimized.unwrap_or(false));
        let target_pal = palette_for(
            self.cfg.skin,
            self.cover_stats,
            self.cfg.yandex_theme,
            self.cfg.dynamic_bg,
        );
        let pal_differs = if is_visible {
            let lerp_t = (dt * 7.0).clamp(0.0, 1.0);
            self.cur_pal = SkinPalette::lerp(&self.cur_pal, &target_pal, lerp_t);
            self.cur_pal.bg != target_pal.bg
                || self.cur_pal.accent != target_pal.accent
                || self.cur_pal.surface != target_pal.surface
                || self.cur_pal.text != target_pal.text
        } else {
            self.cur_pal = target_pal;
            false
        };
        let pal = self.cur_pal;
        self.apply_theme_visuals(ctx, &pal);

        // Wayland/Hyprland background-safe repaint cadence:
        // Combined with vsync: false in main.rs, avoids eglSwapBuffers blocking on occluded surfaces.
        let playing = self.audio.is_playing();
        let bg_active = playing
            || self.sc_searching
            || self.sc_loading_id.is_some()
            || self.lyrics_loading
            || self.vk_syncing
            || self.vk_resolving_key.is_some()
            || self.ym_syncing
            || self.ym_wave_loading
            || self.ym_resolving_key.is_some()
            || self.ytm_syncing
            || self.ytm_resolving_key.is_some();
        let active_anim = pal_differs || bg_active || self.sc_debounce.is_some();

        if is_visible && active_anim {
            ctx.request_repaint_after(Duration::from_millis(28));
        } else if bg_active {
            ctx.request_repaint_after(Duration::from_secs(1));
        }

        // Dynamic debounced SoundCloud search (480ms after typing stops, min 2 chars)
        if let Some((pending_q, since)) = self.sc_debounce.clone()
            && since.elapsed() >= Duration::from_millis(480)
        {
            self.sc_debounce = None;
            if pending_q != self.sc_last_query && pending_q.chars().count() >= 2 {
                self.start_sc_search(pending_q);
            }
        }

        if self.config_dirty && self.last_save.elapsed() > Duration::from_secs(2) {
            self.cfg.last_position_sec = self.audio.position_sec();
            let cfg_clone = self.cfg.clone();
            thread::spawn(move || library::save_config(&cfg_clone));
            self.config_dirty = false;
            self.last_save = Instant::now();
        }

        if self.filter_dirty {
            self.rebuild_filter();
        }

        let pos_sec = self.audio.position_sec();
        let raw_level = if playing { self.audio.level() } else { 0.0 };
        let alpha = if raw_level > self.smooth_level { 0.35 } else { 0.09 };
        self.smooth_level += (raw_level - self.smooth_level) * alpha;
        if playing && is_visible {
            self.bg_phase = (self.bg_phase + dt * (0.45 + self.smooth_level * 1.45)) % 6283.18;
        }
        let live_level = self.smooth_level;
        let glow_color = match self.cfg.skin {
            SkinStyle::SoundCloud => Some(pal.accent),
            SkinStyle::Spotify | SkinStyle::Yandex => {
                if self.cfg.dynamic_bg {
                    self.cover_stats.map(|s| s.dom)
                } else {
                    None
                }
            }
        };

        let cur_lyric_idx = if self.lyrics.synced {
            self.lyrics.index_at((pos_sec.max(0.0) * 1000.0) as u64)
        } else {
            None
        };
        let lyrics_auto_scroll = cur_lyric_idx != self.last_lyric_idx;
        self.last_lyric_idx = cur_lyric_idx;

        let mut player_act = None;
        let mut panel_act = None;

        #[cfg(target_os = "android")]
        {
            if let Some((cookie, ua)) = crate::android::take_vk_session() {
                self.start_vk_sync(cookie, Some(ua));
            }
            if let Some(tok) = crate::android::take_yandex_token() {
                self.start_ym_sync(tok);
            }
            if let Some((cookie, ua)) = crate::android::take_ytm_session() {
                self.start_ytm_sync(cookie, Some(ua));
            }
            let native_ppp = ctx.input(|i| i.viewport().native_pixels_per_point).unwrap_or(ctx.pixels_per_point());
            let snapped = native_ppp.round().clamp(1.0, 4.0);
            if (ctx.pixels_per_point() - snapped).abs() > 0.01 {
                ctx.set_pixels_per_point(snapped);
            }
            ctx.tessellation_options_mut(|o| {
                o.round_text_to_pixels = true;
            });
            let wants_kb = ctx.wants_keyboard_input();
            let cur_text = match self.view {
                AppView::Search => self.search_query.as_str(),
                AppView::Playlists => self.new_playlist_name.as_str(),
                AppView::Settings => self.vk_token_input.as_str(),
                _ => "",
            };
            crate::android::set_soft_keyboard(wants_kb, cur_text);
            let (ime_text, ime_submit) = crate::android::take_ime_events();
            if let Some(txt) = ime_text {
                match self.view {
                    AppView::Search => {
                        if self.search_query != txt {
                            self.search_query = txt;
                            self.filter_dirty = true;
                            if self.search_source != SearchSource::Local {
                                let trimmed = self.search_query.trim().to_string();
                                if trimmed.chars().count() >= 2 {
                                    self.sc_debounce = Some((trimmed, Instant::now()));
                                } else {
                                    self.sc_debounce = None;
                                }
                            }
                        }
                    }
                    AppView::Playlists => {
                        self.new_playlist_name = txt;
                    }
                    AppView::Settings => {
                        self.vk_token_input = txt;
                    }
                    _ => {}
                }
                ctx.request_repaint();
            }
            if ime_submit {
                match self.view {
                    AppView::Search => {
                        if self.search_source != SearchSource::Local {
                            let q = self.search_query.trim().to_string();
                            if !q.is_empty() {
                                self.start_sc_search(q);
                            }
                        }
                    }
                    AppView::Playlists => {
                        let name = self.new_playlist_name.trim().to_string();
                        if !name.is_empty() {
                            self.cfg.playlists.push(Playlist {
                                name,
                                tracks: Vec::new(),
                            });
                            self.selected_playlist = Some(self.cfg.playlists.len() - 1);
                            self.new_playlist_name.clear();
                            self.config_dirty = true;
                        }
                    }
                    AppView::Settings => {
                        let raw = self.vk_token_input.trim().to_string();
                        if !raw.is_empty() {
                            self.start_vk_sync(raw, None);
                        }
                    }
                    _ => {}
                }
                ctx.memory_mut(|m| {
                    if let Some(id) = m.focused() {
                        m.surrender_focus(id);
                    }
                });
                ctx.request_repaint();
            }
            if wants_kb {
                ctx.request_repaint_after(Duration::from_millis(60));
            }
        }

        #[cfg(target_os = "android")]
        let panel_margin = {
            let (top_dp, bot_dp) = crate::android::safe_insets();
            egui::Margin {
                left: 0,
                right: 0,
                top: top_dp.round().clamp(0.0, 96.0) as i8,
                bottom: bot_dp.round().clamp(0.0, 96.0) as i8,
            }
        };
        #[cfg(not(target_os = "android"))]
        let panel_margin = egui::Margin::ZERO;

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(pal.bg).inner_margin(panel_margin))
            .show(ctx, |ui| {
                let outer_rect = ui.ctx().screen_rect();

                // Calm vertical gradient backdrop matching the active skin
                let mut bg_mesh = egui::Mesh::default();
                bg_mesh.colored_vertex(outer_rect.left_top(), pal.bg_top);
                bg_mesh.colored_vertex(outer_rect.right_top(), pal.bg_top);
                bg_mesh.colored_vertex(outer_rect.right_bottom(), pal.bg_bottom);
                bg_mesh.colored_vertex(outer_rect.left_bottom(), pal.bg_bottom);
                bg_mesh.add_triangle(0, 1, 2);
                bg_mesh.add_triangle(0, 2, 3);
                ui.painter().add(bg_mesh);

                // Shimmering cover-reactive background in rhythm with the music
                if self.cfg.reactive_bg
                    && self.cfg.dynamic_bg
                    && !(self.view == AppView::Player && self.cfg.skin == SkinStyle::SoundCloud)
                {
                    let (c1, c2, c3) = if let Some(st) = self.cover_stats {
                        (st.dom, st.secondary, st.avg)
                    } else {
                        (pal.accent, pal.card, pal.bg_top)
                    };
                    paint_reactive_bg(
                        ui.painter(),
                        outer_rect,
                        c1,
                        c2,
                        c3,
                        self.bg_phase,
                        live_level,
                        pal.dark,
                    );
                }

                if self.view == AppView::Player {
                    let fav = self
                        .current_path
                        .as_ref()
                        .map(|p| self.cfg.favorites.contains(p))
                        .unwrap_or(false);
                    let ps = PlayerViewState {
                        track: self.current_track(),
                        cover: self.cover_tex.as_ref(),
                        glow_color,
                        playing,
                        position_sec: pos_sec,
                        duration_sec: self.current_duration,
                        volume: self.cfg.volume,
                        muted: self.cfg.muted,
                        speed: self.cfg.speed,
                        shuffle: self.cfg.shuffle,
                        repeat: self.cfg.repeat,
                        favorite: fav,
                        eq_enabled: self.cfg.eq.enabled,
                        skin: self.cfg.skin,
                        waveform: &self.waveform,
                        waveform_enabled: self.cfg.waveform_enabled,
                        show_tech_badge: self.cfg.show_tech_badge,
                        has_lyrics: !self.lyrics.is_empty(),
                        live_level,
                    };
                    player_act = Some(render_player(ui, &pal, &ps));
                } else {
                    let prev_search = self.search_query.clone();
                    let prev_fav = self.only_favorites;
                    let prev_sort = self.sort_order;
                    let focus = std::mem::take(&mut self.focus_search);
                    let current_track = self
                        .current_path
                        .as_ref()
                        .and_then(|p| self.library.iter().find(|t| &t.path == p));
                    let mut state = PanelState {
                        view: self.view,
                        cfg: &mut self.cfg,
                        library: &self.library,
                        filtered_indices: &self.filtered_indices,
                        queue: &self.queue,
                        current_track,
                        current_path: self.current_path.as_deref(),
                        cover: self.cover_tex.as_ref(),
                        playing,
                        position_sec: pos_sec,
                        duration_sec: self.current_duration,
                        lyrics: &self.lyrics,
                        lyrics_loading: self.lyrics_loading,
                        search_source: &mut self.search_source,
                        search_query: &mut self.search_query,
                        focus_search: focus,
                        sc_results: &self.sc_results,
                        sc_thumbs: &self.sc_thumbs,
                        sc_searching: self.sc_searching,
                        sc_loading_id: self.sc_loading_id,
                        sc_error: self.sc_error.as_deref(),
                        only_favorites: &mut self.only_favorites,
                        sort_order: &mut self.sort_order,
                        scanning: self.scanning,
                        new_playlist_name: &mut self.new_playlist_name,
                        selected_playlist: &mut self.selected_playlist,
                        lyrics_auto_scroll,
                        update_available: self.update_available.as_ref(),
                        update_checking: self.update_checking,
                        update_installing: self.update_installing,
                        update_status: self.update_status.as_deref(),
                        vk_token_input: &mut self.vk_token_input,
                        vk_cache: &self.vk_cache,
                        vk_syncing: self.vk_syncing,
                        vk_error: self.vk_error.as_deref(),
                        vk_resolving_key: self.vk_resolving_key.as_deref(),
                        vk_tab_active: &mut self.vk_tab_active,
                        vk_playlist_idx: &mut self.vk_playlist_idx,
                        ym_token_input: &mut self.ym_token_input,
                        ym_cache: &self.ym_cache,
                        ym_syncing: self.ym_syncing,
                        ym_wave_loading: self.ym_wave_loading,
                        ym_error: self.ym_error.as_deref(),
                        ym_resolving_key: self.ym_resolving_key.as_deref(),
                        ym_tab_active: &mut self.ym_tab_active,
                        ym_section: &mut self.ym_section,
                        ym_wave_active: self.ym_wave_active,
                        ym_wave_idx: self.ym_wave_idx,
                        ytm_token_input: &mut self.ytm_token_input,
                        ytm_cache: &self.ytm_cache,
                        ytm_syncing: self.ytm_syncing,
                        ytm_error: self.ytm_error.as_deref(),
                        ytm_resolving_key: self.ytm_resolving_key.as_deref(),
                        ytm_tab_active: &mut self.ytm_tab_active,
                        ytm_playlist_idx: &mut self.ytm_playlist_idx,
                    };
                    panel_act = Some(render_subview(ui, &pal, &mut state));
                    if self.search_query != prev_search {
                        self.filter_dirty = true;
                        if self.view == AppView::Search
                            && self.search_source != SearchSource::Local
                        {
                            let trimmed = self.search_query.trim().to_string();
                            if trimmed.chars().count() >= 2 {
                                self.sc_debounce = Some((trimmed, Instant::now()));
                            } else {
                                self.sc_debounce = None;
                            }
                        }
                    }
                    if self.only_favorites != prev_fav || self.sort_order != prev_sort {
                        self.filter_dirty = true;
                    }
                }

                // Subtle update banner when a newer GitHub Release is available
                let mut trigger_install = false;
                if let Some(info) = self.update_available.as_ref()
                    && !self.update_dismissed
                    && !self.update_installing
                    && self.view == AppView::Player
                {
                    let msg = format!("Доступно обновление v{} — Обновить", info.version);
                    let f = font_med(12.0);
                    let g = ui.painter().layout_no_wrap(msg.clone(), f.clone(), pal.text);
                    let pill_w = g.size().x + 48.0;
                    let r = egui::Rect::from_center_size(
                        pos2(outer_rect.center().x, outer_rect.top() + 56.0),
                        vec2(pill_w, 30.0),
                    );
                    let click_r = egui::Rect::from_min_max(r.min, pos2(r.right() - 26.0, r.bottom()));
                    let close_r = egui::Rect::from_min_max(pos2(r.right() - 26.0, r.top()), r.max);
                    let resp = ui.interact(click_r, ui.id().with("upd_banner"), egui::Sense::click());
                    let close_resp = ui.interact(close_r, ui.id().with("upd_close"), egui::Sense::click());
                    if resp.hovered() || close_resp.hovered() {
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    ui.painter().rect_filled(r, CornerRadius::same(15), pal.surface);
                    ui.painter().rect_stroke(r, CornerRadius::same(15), Stroke::new(1.0, pal.accent), egui::StrokeKind::Inside);
                    ui.painter().text(
                        pos2(click_r.center().x + 4.0, r.center().y),
                        Align2::CENTER_CENTER,
                        msg,
                        f,
                        pal.text,
                    );
                    ui.painter().text(
                        close_r.center(),
                        Align2::CENTER_CENTER,
                        "×",
                        font_med(14.0),
                        pal.text_2,
                    );
                    if resp.clicked() {
                        trigger_install = true;
                    }
                    if close_resp.clicked() {
                        self.update_dismissed = true;
                    }
                }
                if trigger_install {
                    self.start_update_install();
                }

                // Drag-over overlay
                if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
                    ui.painter().rect_filled(
                        outer_rect,
                        CornerRadius::ZERO,
                        with_alpha(pal.bg, 0.82),
                    );
                    ui.painter().text(
                        outer_rect.center(),
                        Align2::CENTER_CENTER,
                        "Отпусти файлы или папки",
                        font_med(16.0),
                        pal.text,
                    );
                }

                // Toast
                if let Some((msg, at)) = self.toast.as_ref() {
                    if at.elapsed() < Duration::from_secs(2) {
                        let f = font_reg(12.5);
                        let max_w = (outer_rect.width() - 56.0).max(160.0);
                        let g = ui.painter().layout(msg.clone(), f, Color32::WHITE, max_w);
                        let r = egui::Rect::from_center_size(
                            pos2(
                                outer_rect.center().x,
                                outer_rect.bottom() - 82.0 - (g.size().y - 16.0).max(0.0) * 0.5,
                            ),
                            vec2(g.size().x + 28.0, (g.size().y + 16.0).max(32.0)),
                        );
                        ui.painter().rect_filled(
                            r,
                            CornerRadius::same(16),
                            with_alpha(Color32::BLACK, 0.84),
                        );
                        let text_pos = pos2(
                            r.center().x - g.size().x * 0.5,
                            r.center().y - g.size().y * 0.5,
                        );
                        ui.painter().galley(text_pos, g, Color32::WHITE);
                        ctx.request_repaint_after(Duration::from_millis(120));
                    } else {
                        self.toast = None;
                    }
                }
            });

        if let Some(a) = player_act {
            self.handle_player_actions(a);
        }
        if let Some(a) = panel_act {
            self.handle_panel_actions(a);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cfg.last_position_sec = self.audio.position_sec();
        library::save_config(&self.cfg);
    }
}
