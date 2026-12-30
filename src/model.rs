use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const EQ_FREQS: [f32; 10] = [
    32.0, 64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_LABELS: [&str; 10] = [
    "32", "64", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Track {
    pub path: PathBuf,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_sec: u64,
    pub format: String,
    #[serde(default)]
    pub bitrate_kbps: Option<u32>,
    #[serde(default)]
    pub sample_rate: Option<u32>,
}

impl Track {
    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            self.path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Unknown Track")
        } else {
            &self.title
        }
    }

    pub fn display_artist(&self) -> &str {
        if self.artist.is_empty() {
            "Неизвестный исполнитель"
        } else {
            &self.artist
        }
    }

    pub fn tech_badge(&self) -> String {
        let mut parts = Vec::with_capacity(3);
        if !self.format.is_empty() {
            parts.push(self.format.to_uppercase());
        }
        if let Some(br) = self.bitrate_kbps
            && br > 0
        {
            parts.push(format!("{br} kbps"));
        }
        if let Some(sr) = self.sample_rate
            && sr > 0
        {
            if sr % 1000 == 0 {
                parts.push(format!("{} kHz", sr / 1000));
            } else {
                parts.push(format!("{:.1} kHz", sr as f32 / 1000.0));
            }
        }
        parts.join(" · ")
    }
}

pub fn format_time(secs: f64) -> String {
    if !secs.is_finite() || secs < 0.0 {
        return "0:00".to_string();
    }
    let total = secs.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Playlist {
    pub name: String,
    pub tracks: Vec<PathBuf>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SkinStyle {
    #[default]
    #[serde(alias = "Mono")]
    Spotify,
    Yandex,
    SoundCloud,
}

impl SkinStyle {
    pub const ALL: [SkinStyle; 3] = [
        SkinStyle::Spotify,
        SkinStyle::Yandex,
        SkinStyle::SoundCloud,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SkinStyle::Spotify => "Spotify",
            SkinStyle::Yandex => "Яндекс",
            SkinStyle::SoundCloud => "SoundCloud",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum YandexTheme {
    #[default]
    Dark,
    Light,
}

impl YandexTheme {
    pub fn is_dark(self) -> bool {
        matches!(self, YandexTheme::Dark)
    }

    pub fn label(self) -> &'static str {
        match self {
            YandexTheme::Dark => "Тёмная",
            YandexTheme::Light => "Светлая",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            RepeatMode::Off => "Выкл",
            RepeatMode::All => "Все",
            RepeatMode::One => "Один",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppView {
    #[default]
    Player,
    Search,
    Queue,
    Playlists,
    Lyrics,
    Settings,
}

impl AppView {
    pub fn title(self) -> &'static str {
        match self {
            AppView::Player => "AIzbik",
            AppView::Search => "Поиск и медиатека",
            AppView::Queue => "Очередь",
            AppView::Playlists => "Плейлисты",
            AppView::Lyrics => "Текст песни",
            AppView::Settings => "Звук и оформление",
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SortOrder {
    #[default]
    ArtistTitle,
    Title,
    Album,
    Duration,
    Recent,
}

impl SortOrder {
    pub const ALL: [SortOrder; 5] = [
        SortOrder::ArtistTitle,
        SortOrder::Title,
        SortOrder::Album,
        SortOrder::Duration,
        SortOrder::Recent,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortOrder::ArtistTitle => "Исполнитель",
            SortOrder::Title => "Название",
            SortOrder::Album => "Альбом",
            SortOrder::Duration => "Длина",
            SortOrder::Recent => "Путь",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EqSettings {
    pub enabled: bool,
    pub bands_db: [f32; 10],
    pub preamp_db: f32,
}

impl Default for EqSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            bands_db: [0.0; 10],
            preamp_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EqPreset {
    pub name: &'static str,
    pub bands: [f32; 10],
}

pub const EQ_PRESETS: [EqPreset; 6] = [
    EqPreset {
        name: "Flat",
        bands: [0.0; 10],
    },
    EqPreset {
        name: "Bass",
        bands: [6.0, 5.0, 3.5, 1.5, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0],
    },
    EqPreset {
        name: "Vocal",
        bands: [-2.0, -1.5, 0.0, 2.0, 4.0, 4.5, 3.0, 1.5, 0.0, -1.0],
    },
    EqPreset {
        name: "Rock",
        bands: [4.0, 3.0, 1.5, -0.5, -1.5, 0.5, 2.5, 3.5, 4.0, 3.5],
    },
    EqPreset {
        name: "Electronic",
        bands: [5.0, 4.0, 2.0, 0.0, -1.5, 1.0, 2.0, 3.5, 4.5, 4.0],
    },
    EqPreset {
        name: "Night",
        bands: [-3.0, -2.0, 0.0, 1.0, 1.5, 1.0, 0.0, -1.5, -2.5, -3.5],
    },
];

#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct TrackLyrics {
    pub synced: bool,
    pub lines: Vec<LyricLine>,
    pub plain: String,
}

impl TrackLyrics {
    pub fn is_empty(&self) -> bool {
        self.lines.is_empty() && self.plain.trim().is_empty()
    }

    pub fn index_at(&self, pos_ms: u64) -> Option<usize> {
        if !self.synced || self.lines.is_empty() {
            return None;
        }
        let mut lo = 0usize;
        let mut hi = self.lines.len();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.lines[mid].time_ms <= pos_ms {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        lo.checked_sub(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OnlineSource {
    #[default]
    Auto,
    SoundCloud,
    Hitmo,
}

impl OnlineSource {
    pub fn label(self) -> &'static str {
        match self {
            OnlineSource::Auto => "Авто (SC → Hitmo)",
            OnlineSource::SoundCloud => "SoundCloud",
            OnlineSource::Hitmo => "Hitmo (РФ)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub skin: SkinStyle,
    pub yandex_theme: YandexTheme,
    pub online_source: OnlineSource,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub eq: EqSettings,
    pub folders: Vec<PathBuf>,
    pub favorites: Vec<PathBuf>,
    pub playlists: Vec<Playlist>,
    pub last_track: Option<PathBuf>,
    pub last_position_sec: f64,
    pub dynamic_bg: bool,
    pub reactive_bg: bool,
    pub waveform_enabled: bool,
    pub show_tech_badge: bool,
    pub vk_token: Option<String>,
    pub vk_user_name: Option<String>,
    pub yandex_token: Option<String>,
    pub yandex_user_name: Option<String>,
    pub ytm_token: Option<String>,
    pub ytm_user_name: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            skin: SkinStyle::Spotify,
            yandex_theme: YandexTheme::Dark,
            online_source: OnlineSource::Auto,
            volume: 0.78,
            muted: false,
            speed: 1.0,
            shuffle: false,
            repeat: RepeatMode::Off,
            eq: EqSettings::default(),
            folders: Vec::new(),
            favorites: Vec::new(),
            playlists: Vec::new(),
            last_track: None,
            last_position_sec: 0.0,
            dynamic_bg: true,
            reactive_bg: true,
            waveform_enabled: false,
            show_tech_badge: true,
            vk_token: None,
            vk_user_name: None,
            yandex_token: None,
            yandex_user_name: None,
            ytm_token: None,
            ytm_user_name: None,
        }
    }
}
