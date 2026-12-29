use crate::model::{AppConfig, LyricLine, Track, TrackLyrics};
use image::RgbaImage;
use lofty::config::ParseOptions;
use lofty::file::AudioFile;
use lofty::prelude::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::Accessor;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "ogg", "opus", "wav", "m4a", "aac", "alac"];
const COVER_NAMES: &[&str] = &[
    "cover.jpg",
    "cover.jpeg",
    "cover.png",
    "cover.webp",
    "folder.jpg",
    "folder.jpeg",
    "folder.png",
    "front.jpg",
    "front.png",
];

pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    if let Some(dir) = crate::android::data_dir() {
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("aizbik");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// User-accessible tracks folder (`~/Music/AIzbik` on Linux, `C:\Users\<User>\Music\AIzbik` on Windows, `/storage/emulated/0/Music/AIzbik` on Android).
pub fn music_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        let pub_dir = PathBuf::from("/storage/emulated/0/Music/AIzbik");
        if fs::create_dir_all(&pub_dir).is_ok() {
            return pub_dir;
        }
        let fallback = data_dir().join("Music");
        let _ = fs::create_dir_all(&fallback);
        return fallback;
    }
    #[cfg(not(target_os = "android"))]
    {
        let base = dirs::audio_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(data_dir);
        let dir = base.join("AIzbik");
        let _ = fs::create_dir_all(&dir);
        dir
    }
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn library_cache_path() -> PathBuf {
    data_dir().join("library.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    let mut cfg: AppConfig = fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    #[cfg(target_os = "android")]
    if cfg.folders.is_empty() {
        let sys_music = PathBuf::from("/storage/emulated/0/Music");
        if sys_music.exists() {
            cfg.folders.push(sys_music);
        }
    }
    cfg
}

pub fn save_config(cfg: &AppConfig) {
    let path = config_path();
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

pub fn load_library_cache() -> Vec<Track> {
    let path = library_cache_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<Track>>(&s).ok())
        .map(|list| list.into_iter().filter(|t| t.path.exists()).collect())
        .unwrap_or_default()
}

pub fn save_library_cache(tracks: &[Track]) {
    let path = library_cache_path();
    if let Ok(json) = serde_json::to_string(tracks) {
        let _ = fs::write(path, json);
    }
}

pub fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn scan_paths(paths: &[PathBuf]) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for root in paths {
        if !root.exists() {
            continue;
        }
        if root.is_file() {
            if is_audio_file(root) && seen.insert(root.clone()) {
                tracks.push(read_track_metadata(root));
            }
            continue;
        }
        for entry in WalkDir::new(root)
            .follow_links(true)
            .into_iter()
            .filter_map(Result::ok)
        {
            let p = entry.path();
            if p.is_file() && is_audio_file(p) && seen.insert(p.to_path_buf()) {
                tracks.push(read_track_metadata(p));
            }
        }
    }
    tracks
}

pub fn read_track_metadata(path: &Path) -> Track {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let fallback_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown")
        .to_string();

    let mut title = fallback_title.clone();
    let mut artist = String::new();
    let mut album = String::new();
    let mut duration_sec = 0u64;
    let mut bitrate_kbps = None;
    let mut sample_rate = None;

    let parse_opts = ParseOptions::new().read_cover_art(false);
    if let Ok(probe) = Probe::open(path)
        && let Ok(tagged) = probe.options(parse_opts).read()
    {
        let props = tagged.properties();
        duration_sec = props.duration().as_secs();
        bitrate_kbps = props.audio_bitrate();
        sample_rate = props.sample_rate();

        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title()
                && !t.trim().is_empty()
            {
                title = t.trim().to_string();
            }
            if let Some(a) = tag.artist()
                && !a.trim().is_empty()
            {
                artist = a.trim().to_string();
            }
            if let Some(al) = tag.album()
                && !al.trim().is_empty()
            {
                album = al.trim().to_string();
            }
        }
    }

    // Parse "Artist - Title" fallback if tag is missing
    if artist.is_empty()
        && let Some((a, t)) = fallback_title.split_once(" - ")
        && !a.trim().is_empty()
        && !t.trim().is_empty()
    {
        artist = a.trim().to_string();
        title = t.trim().to_string();
    }

    Track {
        path: path.to_path_buf(),
        title,
        artist,
        album,
        duration_sec,
        format: ext,
        bitrate_kbps,
        sample_rate,
    }
}

/// Loads embedded cover art, falling back to `cover.*`/`folder.*` next to the audio file.
pub fn load_cover_image(path: &Path) -> Option<RgbaImage> {
    if let Ok(probe) = Probe::open(path)
        && let Ok(tagged) = probe.read()
    {
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
        if let Some(tag) = tag
            && let Some(pic) = tag.pictures().first()
            && let Ok(img) = image::load_from_memory(pic.data())
        {
            let img = if img.width() > 640 || img.height() > 640 {
                img.thumbnail(640, 640)
            } else {
                img
            };
            return Some(img.to_rgba8());
        }
    }

    let sidecar_jpg = path.with_extension("jpg");
    if sidecar_jpg.exists()
        && let Ok(img) = image::open(&sidecar_jpg)
    {
        let img = if img.width() > 640 || img.height() > 640 {
            img.thumbnail(640, 640)
        } else {
            img
        };
        return Some(img.to_rgba8());
    }

    if let Some(parent) = path.parent() {
        for name in COVER_NAMES {
            let candidate = parent.join(name);
            if candidate.exists()
                && let Ok(img) = image::open(&candidate)
            {
                let img = if img.width() > 640 || img.height() > 640 {
                    img.thumbnail(640, 640)
                } else {
                    img
                };
                return Some(img.to_rgba8());
            }
        }
    }

    None
}

/// Loads `<track>.lrc` (or `.txt` fallback) next to the track file.
pub fn load_lyrics(track_path: &Path) -> TrackLyrics {
    let lrc_path = track_path.with_extension("lrc");
    if let Ok(content) = fs::read_to_string(&lrc_path) {
        return parse_lrc(&content);
    }
    let txt_path = track_path.with_extension("txt");
    if let Ok(content) = fs::read_to_string(&txt_path) {
        return TrackLyrics {
            synced: false,
            lines: Vec::new(),
            plain: content,
        };
    }
    // Check embedded USLT/lyrics tag
    if let Ok(probe) = Probe::open(track_path)
        && let Ok(tagged) = probe
            .options(ParseOptions::new().read_cover_art(false))
            .read()
        && let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag())
        && let Some(text) = tag.get_string(&lofty::tag::ItemKey::Lyrics)
        && !text.trim().is_empty()
    {
        return parse_lrc(text);
    }

    TrackLyrics::default()
}

pub fn parse_lrc(raw: &str) -> TrackLyrics {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut plain_lines: Vec<String> = Vec::new();
    let mut offset_ms: i64 = 0;

    for raw_line in raw.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        // Check [offset:+/-ms]
        if let Some(rest) = line.strip_prefix("[offset:").and_then(|s| s.strip_suffix(']')) {
            offset_ms = rest.trim().parse::<i64>().unwrap_or(0);
            continue;
        }

        let mut cur = line;
        let mut timestamps = Vec::new();
        while let Some(after_open) = cur.strip_prefix('[') {
            if let Some(close_idx) = after_open.find(']') {
                let tag = &after_open[..close_idx];
                if let Some(ms) = parse_lrc_time(tag) {
                    timestamps.push(ms);
                    cur = &after_open[close_idx + 1..];
                    continue;
                }
            }
            break;
        }

        let text = cur.trim();
        if !timestamps.is_empty() {
            for ts in timestamps {
                let adj = (ts as i64 - offset_ms).max(0) as u64;
                lines.push(LyricLine {
                    time_ms: adj,
                    text: text.to_string(),
                });
            }
        } else if !(line.starts_with('[') && line.ends_with(']') && line.contains(':')) {
            plain_lines.push(line.to_string());
        }
    }

    if !lines.is_empty() {
        lines.sort_by_key(|l| l.time_ms);
        let plain = lines
            .iter()
            .map(|l| l.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        TrackLyrics {
            synced: true,
            lines,
            plain,
        }
    } else {
        TrackLyrics {
            synced: false,
            lines: Vec::new(),
            plain: plain_lines.join("\n"),
        }
    }
}

fn parse_lrc_time(tag: &str) -> Option<u64> {
    let (m_str, s_part) = tag.split_once(':')?;
    let mins: u64 = m_str.trim().parse().ok()?;
    let (secs_str, frac_str) = if let Some((s, f)) = s_part.split_once('.') {
        (s, f)
    } else if let Some((s, f)) = s_part.split_once(':') {
        (s, f)
    } else {
        (s_part, "0")
    };
    let secs: u64 = secs_str.trim().parse().ok()?;
    let ms: u64 = match frac_str.len() {
        0 => 0,
        1 => frac_str.parse::<u64>().ok()? * 100,
        2 => frac_str.parse::<u64>().ok()? * 10,
        _ => frac_str[..3].parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1_000 + ms)
}
