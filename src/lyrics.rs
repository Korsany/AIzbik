use crate::library::parse_lrc;
use crate::model::{Track, TrackLyrics};
use serde::Deserialize;
use std::fs;
use std::time::Duration;

const UA: &str = "AIzbik/0.1 (https://github.com/Korsany/AIzbik)";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrcLibItem {
    #[serde(default)]
    track_name: String,
    #[serde(default)]
    artist_name: String,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Cleans bracketed noise like `(Official Audio)`, `[prod. ...]`, `(slowed + reverb)`.
fn clean_title_noise(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut depth_paren = 0usize;
    let mut depth_brack = 0usize;
    for ch in raw.chars() {
        match ch {
            '(' => depth_paren += 1,
            ')' => depth_paren = depth_paren.saturating_sub(1),
            '[' => depth_brack += 1,
            ']' => depth_brack = depth_brack.saturating_sub(1),
            _ if depth_paren == 0 && depth_brack == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Splits SoundCloud-style `"Artist - Title"` titles into `(artist, title)`.
fn extract_artist_title(track: &Track) -> (String, String) {
    let raw_title = clean_title_noise(track.display_title());
    let raw_artist = clean_title_noise(track.display_artist());

    for sep in [" — ", " – ", " - "] {
        if let Some((a, t)) = raw_title.split_once(sep) {
            let a = a.trim();
            let t = t.trim();
            if !a.is_empty() && !t.is_empty() {
                return (a.to_string(), t.to_string());
            }
        }
    }

    let artist = if raw_artist == "Неизвестный исполнитель" || raw_artist == "SoundCloud" {
        String::new()
    } else {
        raw_artist
    };
    (artist, raw_title)
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() || c.is_whitespace() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn word_overlap(a: &str, b: &str) -> f32 {
    let na = norm(a);
    let nb = norm(b);
    if na.is_empty() || nb.is_empty() {
        return 0.0;
    }
    if na == nb {
        return 1.0;
    }
    let wa: Vec<&str> = na.split_whitespace().collect();
    let wb: Vec<&str> = nb.split_whitespace().collect();
    let hits = wa.iter().filter(|w| wb.contains(w)).count();
    hits as f32 / wa.len().max(wb.len()).max(1) as f32
}

fn pick_best(
    items: Vec<LrcLibItem>,
    artist: &str,
    title: &str,
    duration_sec: u64,
) -> Option<LrcLibItem> {
    let mut best: Option<(f32, LrcLibItem)> = None;
    for item in items {
        let has_synced = item
            .synced_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_plain = item
            .plain_lyrics
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_synced && !has_plain {
            continue;
        }

        let title_sim = word_overlap(title, &item.track_name);
        if title_sim < 0.45 {
            continue;
        }
        let artist_sim = if artist.is_empty() {
            0.5
        } else {
            word_overlap(artist, &item.artist_name)
        };
        let dur_bonus = match (duration_sec, item.duration) {
            (d, Some(id)) if d > 0 => {
                let diff = (d as f64 - id).abs();
                if diff <= 4.0 {
                    0.35
                } else if diff <= 12.0 {
                    0.15
                } else {
                    -0.25
                }
            }
            _ => 0.0,
        };
        let sync_bonus = if has_synced { 0.30 } else { 0.0 };
        let score = title_sim * 2.0 + artist_sim * 1.2 + dur_bonus + sync_bonus;

        if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            best = Some((score, item));
        }
    }
    best.map(|(_, item)| item)
}

fn clean_artist(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    for prefix in ["BY ", "by ", "By ", "prod. ", "prod ", "PROD. "] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim().to_string();
        }
    }
    for sep in [" feat. ", " ft. ", " feat ", " ft ", " & ", ", ", " x ", " × "] {
        if let Some((first, _)) = s.split_once(sep) {
            let first = first.trim();
            if !first.is_empty() {
                s = first.to_string();
            }
        }
    }
    s
}

#[derive(Deserialize)]
struct SuggestResp {
    #[serde(default)]
    data: Vec<SuggestItem>,
}

#[derive(Deserialize)]
struct SuggestItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: SuggestArtist,
}

#[derive(Deserialize, Default)]
struct SuggestArtist {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct LyricsOvhResp {
    #[serde(default)]
    lyrics: String,
}

fn suggest_canonical(artist: &str, title: &str) -> Option<(String, String)> {
    let q = if artist.is_empty() {
        title.to_string()
    } else {
        format!("{artist} {title}")
    };
    let url = format!("https://api.lyrics.ovh/suggest/{}", url_encode(&q));
    let ag: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .into();
    let resp: SuggestResp = ag
        .get(&url)
        .header("User-Agent", UA)
        .call()
        .ok()?
        .body_mut()
        .read_json()
        .ok()?;
    for item in resp.data.into_iter().take(5) {
        if word_overlap(title, &item.title) >= 0.45 && !item.artist.name.is_empty() {
            return Some((item.artist.name, item.title));
        }
    }
    None
}

fn query_lyrics_ovh(artist: &str, title: &str) -> Option<String> {
    if artist.is_empty() || title.is_empty() {
        return None;
    }
    let url = format!(
        "https://api.lyrics.ovh/v1/{}/{}",
        url_encode(artist),
        url_encode(title)
    );
    let ag: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(7)))
        .build()
        .into();
    let resp: LyricsOvhResp = ag
        .get(&url)
        .header("User-Agent", UA)
        .call()
        .ok()?
        .body_mut()
        .read_json()
        .ok()?;
    let text = resp.lyrics.trim().to_string();
    if text.len() > 20 { Some(text) } else { None }
}

fn query_lrclib(url: &str) -> Vec<LrcLibItem> {
    let ag: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .build()
        .into();
    ag.get(url)
        .header("User-Agent", UA)
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_json::<Vec<LrcLibItem>>().ok())
        .unwrap_or_default()
}

/// Fetches synced/plain lyrics via multi-stage cascade:
/// 1) LRCLIB (exact -> combined -> title-only)
/// 2) Deezer Suggest canonicalization -> LRCLIB
/// 3) lyrics.ovh plain lyrics fallback
/// Caches `.lrc`/`.txt` next to the audio file for instant offline reopen.
pub fn fetch_online_lyrics(track: &Track) -> TrackLyrics {
    let (raw_artist, title) = extract_artist_title(track);
    if title.is_empty() {
        return TrackLyrics::default();
    }
    let artist = clean_artist(&raw_artist);

    // 1) LRCLIB precise artist + track search
    let mut items = if !artist.is_empty() {
        let url = format!(
            "https://lrclib.net/api/search?artist_name={}&track_name={}",
            url_encode(&artist),
            url_encode(&title)
        );
        query_lrclib(&url)
    } else {
        Vec::new()
    };

    // 2) LRCLIB combined query
    if items.is_empty() && !artist.is_empty() {
        let q = format!("{artist} {title}");
        let url = format!("https://lrclib.net/api/search?q={}", url_encode(&q));
        items = query_lrclib(&url);
    }

    // 3) LRCLIB title-only query (works when uploader name != artist)
    if pick_best_preview(&items, &artist, &title).is_none() {
        let url = format!("https://lrclib.net/api/search?q={}", url_encode(&title));
        let title_items = query_lrclib(&url);
        if !title_items.is_empty() {
            items.extend(title_items);
        }
    }

    // 4) Deezer Suggest canonicalization -> retry LRCLIB with official artist/title
    let mut canonical: Option<(String, String)> = None;
    if pick_best_preview(&items, &artist, &title).is_none() {
        canonical = suggest_canonical(&artist, &title);
        if let Some((ref ca, ref ct)) = canonical {
            let url = format!(
                "https://lrclib.net/api/search?artist_name={}&track_name={}",
                url_encode(ca),
                url_encode(ct)
            );
            items.extend(query_lrclib(&url));
        }
    }

    let (match_artist, match_title) = canonical
        .as_ref()
        .map(|(a, t)| (a.as_str(), t.as_str()))
        .unwrap_or((artist.as_str(), title.as_str()));

    if let Some(best) = pick_best(items, match_artist, match_title, track.duration_sec) {
        if let Some(synced) = best.synced_lyrics.filter(|s| !s.trim().is_empty()) {
            let lrc_path = track.path.with_extension("lrc");
            let _ = fs::write(&lrc_path, &synced);
            return parse_lrc(&synced);
        }
        if let Some(plain) = best.plain_lyrics.filter(|s| !s.trim().is_empty()) {
            let txt_path = track.path.with_extension("txt");
            let _ = fs::write(&txt_path, &plain);
            return TrackLyrics {
                synced: false,
                lines: Vec::new(),
                plain,
            };
        }
    }

    // 5) Fallback: lyrics.ovh plain lyrics (try cleaned artist+title, then canonical)
    let ovh_plain = query_lyrics_ovh(&artist, &title).or_else(|| {
        let (ca, ct) = canonical.or_else(|| suggest_canonical(&artist, &title))?;
        query_lyrics_ovh(&ca, &ct)
    });
    if let Some(plain) = ovh_plain {
        let txt_path = track.path.with_extension("txt");
        let _ = fs::write(&txt_path, &plain);
        return TrackLyrics {
            synced: false,
            lines: Vec::new(),
            plain,
        };
    }

    TrackLyrics::default()
}

fn pick_best_preview<'a>(items: &'a [LrcLibItem], _artist: &str, title: &str) -> Option<&'a LrcLibItem> {
    items.iter().find(|item| word_overlap(title, &item.track_name) >= 0.45)
}
