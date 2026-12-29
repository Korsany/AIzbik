use crate::library::data_dir;
use crate::model::{OnlineSource, Track};
use crate::soundcloud::{self, ScTrack};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

const VK_API_BASE: &str = "https://api.vk.com/method";
const VK_API_VERSION: &str = "5.131";
const VK_UA: &str = "KateMobileAndroid/56 lite-460 (Android 4.4.2; SDK 19; x86; unknown Android SDK built for x86; en)";

/// Standard Kate Mobile implicit OAuth flow (gives `audio` scope without embedding a WebView).
pub const OAUTH_URL: &str = "https://oauth.vk.com/authorize?client_id=2685278&scope=audio,offline&redirect_uri=https://oauth.vk.com/blank.html&display=page&response_type=token&v=5.131";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VkTrack {
    pub id: i64,
    pub owner_id: i64,
    pub artist: String,
    pub title: String,
    pub duration_sec: u64,
}

impl VkTrack {
    pub fn key(&self) -> String {
        format!("{}_{}", self.owner_id, self.id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VkPlaylist {
    pub id: i64,
    pub owner_id: i64,
    pub access_key: String,
    pub title: String,
    pub count: usize,
    #[serde(default)]
    pub tracks: Vec<VkTrack>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VkCache {
    pub user_id: i64,
    pub user_name: String,
    pub tracks: Vec<VkTrack>,
    pub playlists: Vec<VkPlaylist>,
}

fn cache_path() -> PathBuf {
    data_dir().join("vk_cache.json")
}

pub fn load_cache() -> VkCache {
    fs::read_to_string(cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_cache(cache: &VkCache) {
    if let Ok(json) = serde_json::to_string(cache) {
        let _ = fs::write(cache_path(), json);
    }
}

pub fn clear_cache() {
    let _ = fs::remove_file(cache_path());
}

/// Extracts `access_token` from either a raw token string or a full redirect URL (`#access_token=...&...`).
pub fn extract_token(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Some(pos) = s.find("access_token=") {
        let rest = &s[pos + "access_token=".len()..];
        let tok = rest.split(['&', '#', ' ', '\n', '\r']).next()?.trim();
        if tok.len() >= 16 {
            return Some(tok.to_string());
        }
        return None;
    }
    let cleaned = s.trim_matches(['"', '\'', ' ']);
    if cleaned.len() >= 16 && !cleaned.contains(' ') {
        Some(cleaned.to_string())
    } else {
        None
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .new_agent()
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

#[derive(Deserialize)]
struct VkEnvelope<T> {
    response: Option<T>,
    error: Option<VkApiError>,
}

#[derive(Deserialize)]
struct VkApiError {
    error_code: i32,
    error_msg: String,
}

fn map_vk_error(err: VkApiError) -> String {
    match err.error_code {
        5 => "Токен VK недействителен или устарел — войди заново".to_string(),
        9 => "Слишком много запросов к VK — подожди минуту".to_string(),
        14 => "VK запросил капчу — попробуй позже или без VPN".to_string(),
        15 | 201 | 203 => "Нет доступа к аудиозаписям (проверь права токена)".to_string(),
        25 => "Нужно подтвердить вход в VK (токен требует ре-авторизации)".to_string(),
        _ => format!("Ошибка VK ({}): {}", err.error_code, err.error_msg),
    }
}

fn vk_get<T: for<'de> Deserialize<'de>>(
    method: &str,
    params: &[(&str, String)],
    token: &str,
) -> Result<T, String> {
    let mut query = format!(
        "access_token={}&v={VK_API_VERSION}",
        url_encode(token)
    );
    for (k, v) in params {
        query.push('&');
        query.push_str(k);
        query.push('=');
        query.push_str(&url_encode(v));
    }
    let url = format!("{VK_API_BASE}/{method}?{query}");
    let env: VkEnvelope<T> = agent()
        .get(&url)
        .header("User-Agent", VK_UA)
        .call()
        .map_err(|e| format!("VK недоступен: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Ошибка ответа VK: {e}"))?;

    if let Some(err) = env.error {
        return Err(map_vk_error(err));
    }
    env.response
        .ok_or_else(|| "Пустой ответ от VK".to_string())
}

#[derive(Deserialize)]
struct VkUser {
    id: i64,
    first_name: String,
    last_name: String,
}

#[derive(Deserialize)]
struct VkList<T> {
    #[serde(default = "Vec::new")]
    items: Vec<T>,
}

#[derive(Deserialize)]
struct RawVkAudio {
    id: i64,
    owner_id: i64,
    #[serde(default)]
    artist: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    duration: u64,
}

#[derive(Deserialize)]
struct RawVkPlaylist {
    id: i64,
    owner_id: i64,
    #[serde(default)]
    access_key: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    count: usize,
}

fn fetch_audio_list(
    token: &str,
    owner_id: i64,
    playlist_id: Option<(i64, &str)>,
    max_items: usize,
) -> Result<Vec<VkTrack>, String> {
    let mut all = Vec::new();
    let mut offset = 0usize;
    let page = 200usize;

    while all.len() < max_items {
        let mut params = vec![
            ("owner_id", owner_id.to_string()),
            ("count", page.to_string()),
            ("offset", offset.to_string()),
        ];
        if let Some((pid, akey)) = playlist_id {
            params.push(("album_id", pid.to_string()));
            if !akey.is_empty() {
                params.push(("access_key", akey.to_string()));
            }
        }
        let resp: VkList<RawVkAudio> = vk_get("audio.get", &params, token)?;
        let fetched = resp.items.len();
        for a in resp.items {
            if a.title.trim().is_empty() {
                continue;
            }
            all.push(VkTrack {
                id: a.id,
                owner_id: a.owner_id,
                artist: a.artist.trim().to_string(),
                title: a.title.trim().to_string(),
                duration_sec: a.duration,
            });
        }
        if fetched < page {
            break;
        }
        offset += page;
        // Small pause to avoid VK flood/captcha triggers
        std::thread::sleep(Duration::from_millis(180));
    }

    Ok(all)
}

/// Validates token, fetches user's profile, saved music ("Моя музыка"), and playlists (metadata only).
pub fn sync_account(token: &str) -> Result<VkCache, String> {
    let users: Vec<VkUser> = vk_get("users.get", &[], token)?;
    let user = users
        .into_iter()
        .next()
        .ok_or_else(|| "VK не вернул профиль пользователя".to_string())?;
    let user_name = format!("{} {}", user.first_name, user.last_name)
        .trim()
        .to_string();

    let tracks = fetch_audio_list(token, user.id, None, 1000)?;

    let mut playlists = Vec::new();
    let pl_params = [
        ("owner_id", user.id.to_string()),
        ("count", "50".to_string()),
    ];
    if let Ok(pl_resp) = vk_get::<VkList<RawVkPlaylist>>("audio.getPlaylists", &pl_params, token) {
        for pl in pl_resp.items.into_iter().take(25) {
            std::thread::sleep(Duration::from_millis(180));
            let pl_tracks = fetch_audio_list(
                token,
                pl.owner_id,
                Some((pl.id, &pl.access_key)),
                400,
            )
            .unwrap_or_default();
            let count = if pl_tracks.is_empty() {
                pl.count
            } else {
                pl_tracks.len()
            };
            playlists.push(VkPlaylist {
                id: pl.id,
                owner_id: pl.owner_id,
                access_key: pl.access_key,
                title: pl.title,
                count,
                tracks: pl_tracks,
            });
        }
    }

    let cache = VkCache {
        user_id: user.id,
        user_name,
        tracks,
        playlists,
    };
    save_cache(&cache);
    Ok(cache)
}

fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c.is_whitespace() {
                c
            } else {
                ' '
            }
        })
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

const NOISE_TAGS: &[&str] = &[
    "remix",
    "slowed",
    "reverb",
    "speed up",
    "sped up",
    "nightcore",
    "cover",
    "karaoke",
    "instrumental",
    "8d",
    "bass boosted",
];

fn score_candidate(vk: &VkTrack, cand: &ScTrack) -> f32 {
    let full_cand = format!("{} {}", cand.artist, cand.title);
    let full_vk = format!("{} {}", vk.artist, vk.title);
    let title_sim = word_overlap(&vk.title, &cand.title)
        .max(word_overlap(&vk.title, &full_cand) * 0.92);
    let artist_sim = word_overlap(&vk.artist, &cand.artist)
        .max(word_overlap(&vk.artist, &full_cand) * 0.85);
    let full_sim = word_overlap(&full_vk, &full_cand);

    let mut score = title_sim * 2.2 + artist_sim * 1.4 + full_sim * 1.2;

    if vk.duration_sec > 0 && cand.duration_sec > 0 {
        let diff = vk.duration_sec.abs_diff(cand.duration_sec);
        if diff <= 4 {
            score += 1.2;
        } else if diff <= 10 {
            score += 0.6;
        } else if diff <= 20 {
            score += 0.1;
        } else if diff > 35 {
            score -= 1.0;
        }
    }

    let vk_low = full_vk.to_lowercase();
    let cand_low = full_cand.to_lowercase();
    for tag in NOISE_TAGS {
        if cand_low.contains(tag) && !vk_low.contains(tag) {
            score -= 0.7;
        }
    }

    score
}

fn pick_best_match(vk: &VkTrack, candidates: Vec<ScTrack>) -> Option<(f32, ScTrack)> {
    let mut best: Option<(f32, ScTrack)> = None;
    for c in candidates {
        let sc = score_candidate(vk, &c);
        if sc < 1.25 {
            continue;
        }
        if best.as_ref().map(|(b, _)| sc > *b).unwrap_or(true) {
            best = Some((sc, c));
        }
    }
    best
}

/// Resolves a VK metadata track via SoundCloud and/or Hitmo (no VK audio URLs requested),
/// downloads & caches it locally, and returns a playable `Track`.
pub fn resolve_and_download(vk: &VkTrack, source: OnlineSource) -> Result<Track, String> {
    let query = format!("{} {}", vk.artist, vk.title).trim().to_string();
    let mut best: Option<(f32, ScTrack)> = None;

    let try_sc = |best: &mut Option<(f32, ScTrack)>| {
        if let Ok(list) = soundcloud::search_tracks(&query)
            && let Some(m) = pick_best_match(vk, list)
            && best.as_ref().map(|(b, _)| m.0 > *b).unwrap_or(true)
        {
            *best = Some(m);
        }
    };
    let try_hitmo = |best: &mut Option<(f32, ScTrack)>| {
        if let Ok(list) = crate::hitmo::search(&query, 15)
            && let Some(m) = pick_best_match(vk, list)
            && best.as_ref().map(|(b, _)| m.0 > *b).unwrap_or(true)
        {
            *best = Some(m);
        }
    };

    match source {
        OnlineSource::SoundCloud => try_sc(&mut best),
        OnlineSource::Hitmo => try_hitmo(&mut best),
        OnlineSource::Auto => {
            try_sc(&mut best);
            // If SoundCloud failed or match wasn't strong enough, also try Hitmo
            if best.as_ref().map(|(s, _)| *s < 3.4).unwrap_or(true) {
                try_hitmo(&mut best);
            }
        }
    }

    let Some((_, chosen)) = best else {
        return Err(format!(
            "Не найден на SC/Hitmo: {} — {}",
            vk.artist, vk.title
        ));
    };

    let mut track = soundcloud::download_and_cache(&chosen)?;
    // Preserve clean VK metadata (artist/title/duration) while keeping source album badge
    if !vk.title.is_empty() {
        track.title = vk.title.clone();
    }
    if !vk.artist.is_empty() {
        track.artist = vk.artist.clone();
    }
    if track.duration_sec == 0 && vk.duration_sec > 0 {
        track.duration_sec = vk.duration_sec;
    }
    Ok(track)
}
