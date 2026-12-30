use crate::library::data_dir;
use crate::model::{OnlineSource, Track};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const YTM_URL: &str = "https://music.youtube.com";
const YTM_API_BASE: &str = "https://music.youtube.com/youtubei/v1";
const YTM_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtmTrack {
    pub video_id: String,
    pub artist: String,
    pub title: String,
    pub duration_sec: u64,
    #[serde(default)]
    pub thumb_url: Option<String>,
}

impl YtmTrack {
    pub fn key(&self) -> String {
        format!("ytm_{}", self.video_id)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YtmPlaylist {
    pub browse_id: String,
    pub title: String,
    pub count: usize,
    #[serde(default)]
    pub tracks: Vec<YtmTrack>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct YtmCache {
    pub user_name: String,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub likes: Vec<YtmTrack>,
    #[serde(default)]
    pub playlists: Vec<YtmPlaylist>,
}

fn cache_path() -> PathBuf {
    data_dir().join("ytm_cache.json")
}

pub fn load_cache() -> YtmCache {
    fs::read_to_string(cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_cache(cache: &YtmCache) {
    if let Ok(json) = serde_json::to_string(cache) {
        let _ = fs::write(cache_path(), json);
    }
}

pub fn clear_cache() {
    let _ = fs::remove_file(cache_path());
}

/// Minimal pure-Rust SHA-1 (FIPS 180-4) used for YouTube `SAPISIDHASH` authorization header.
fn sha1_hex(data: &[u8]) -> String {
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    format!("{h0:08x}{h1:08x}{h2:08x}{h3:08x}{h4:08x}")
}

fn find_cookie_value<'a>(cookie: &'a str, names: &[&str]) -> Option<&'a str> {
    for target in names {
        for pair in cookie.split(';') {
            let p = pair.trim();
            if let Some((k, v)) = p.split_once('=')
                && k.trim() == *target
            {
                let val = v.trim();
                if !val.is_empty() && val != "DELETED" {
                    return Some(val);
                }
            }
        }
    }
    None
}

fn sapisid_auth(cookie: &str) -> Option<String> {
    let sapisid = find_cookie_value(cookie, &["SAPISID", "__Secure-3PAPISID", "__Secure-1PAPISID"])?;
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let hash = sha1_hex(format!("{ts} {sapisid} {YTM_URL}").as_bytes());
    Some(format!("SAPISIDHASH {ts}_{hash}"))
}

fn normalize_cookie(raw: &str) -> Option<String> {
    let s = raw
        .trim()
        .trim_start_matches("Cookie:")
        .trim_start_matches("cookie:")
        .trim();
    if s.is_empty() {
        return None;
    }
    let mut parts: Vec<(String, String)> = Vec::new();
    for pair in s.split(';') {
        let Some((k, v)) = pair.trim().split_once('=') else {
            continue;
        };
        let k = k.trim();
        let v = v.trim();
        if k.is_empty()
            || v.is_empty()
            || v == "DELETED"
            || k.chars().any(|c| c.is_control() || c.is_whitespace())
            || v.chars().any(|c| c.is_control())
        {
            continue;
        }
        if let Some(ex) = parts.iter_mut().find(|(ek, _)| ek == k) {
            if ex.1.len() < v.len() {
                ex.1 = v.to_string();
            }
        } else {
            parts.push((k.to_string(), v.to_string()));
        }
    }
    let joined = parts
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("; ");
    if find_cookie_value(&joined, &["SAPISID", "__Secure-3PAPISID", "__Secure-1PAPISID"]).is_some()
    {
        Some(joined)
    } else {
        None
    }
}

/// Extracts `(cookie_header, optional_user_agent)` from a `Copy as cURL` command or `Cookie:` header.
pub fn extract_session(raw: &str) -> Option<(String, Option<String>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("curl ") || trimmed.starts_with("curl\n") || trimmed.starts_with("curl\r")
    {
        let (cookie_opt, ua_opt) = crate::vk::parse_curl_headers(trimmed);
        let cookie = normalize_cookie(&cookie_opt?)?;
        return Some((cookie, ua_opt.filter(|s| !s.is_empty())));
    }
    normalize_cookie(trimmed).map(|c| (c, None))
}

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
        .http_status_as_error(false)
        .build()
        .new_agent()
}

fn web_remix_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20250101.01.00",
            "hl": "ru",
            "gl": "RU"
        }
    })
}

fn post_innertube(
    ag: &ureq::Agent,
    endpoint: &str,
    cookie: &str,
    ua: &str,
    body: Value,
) -> Result<Value, String> {
    let auth = sapisid_auth(cookie)
        .ok_or_else(|| "В куке нет SAPISID / __Secure-3PAPISID — войди в Google заново".to_string())?;
    let resp = ag
        .post(&format!("{YTM_API_BASE}/{endpoint}?prettyPrint=false"))
        .header("User-Agent", ua)
        .header("Cookie", cookie)
        .header("Authorization", &auth)
        .header("Origin", YTM_URL)
        .header("Referer", &format!("{YTM_URL}/"))
        .header("X-Origin", YTM_URL)
        .header("X-Goog-AuthUser", "0")
        .header("Content-Type", "application/json")
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.7")
        .send(body.to_string().as_str())
        .map_err(|e| format!("YouTube Music недоступен: {e}"))?;

    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Err("Сессия Google недействительна или истекла — войди заново".to_string());
    }
    if status >= 400 {
        return Err(format!("Ошибка YouTube Music API (HTTP {status})"));
    }
    resp.into_body()
        .read_json::<Value>()
        .map_err(|e| format!("Ошибка JSON YouTube Music: {e}"))
}

fn runs_text(v: Option<&Value>) -> String {
    v.and_then(|x| x.get("runs"))
        .and_then(|r| r.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|it| it.get("text").and_then(|t| t.as_str()))
                .collect::<String>()
                .trim()
                .to_string()
        })
        .unwrap_or_default()
}

fn parse_duration(s: &str) -> u64 {
    let parts: Vec<u64> = s
        .trim()
        .split(':')
        .filter_map(|p| p.trim().parse::<u64>().ok())
        .collect();
    match parts.as_slice() {
        [m, sec] => m * 60 + sec,
        [h, m, sec] => h * 3600 + m * 60 + sec,
        _ => 0,
    }
}

fn extract_thumb(v: &Value) -> Option<String> {
    v.get("thumbnail")
        .and_then(|t| t.get("musicThumbnailRenderer"))
        .and_then(|m| m.get("thumbnail"))
        .and_then(|t| t.get("thumbnails"))
        .and_then(|arr| arr.as_array())
        .and_then(|arr| arr.last())
        .and_then(|it| it.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.to_string())
}

fn parse_list_item(item: &Value) -> Option<YtmTrack> {
    let video_id = item
        .get("playlistItemData")
        .and_then(|d| d.get("videoId"))
        .or_else(|| {
            item.get("overlay")
                .and_then(|o| o.get("musicItemThumbnailOverlayRenderer"))
                .and_then(|r| r.get("content"))
                .and_then(|c| c.get("musicPlayButtonRenderer"))
                .and_then(|p| p.get("playNavigationEndpoint"))
                .and_then(|n| n.get("watchEndpoint"))
                .and_then(|w| w.get("videoId"))
        })
        .and_then(|x| x.as_str())?
        .trim()
        .to_string();
    if video_id.is_empty() {
        return None;
    }

    let cols = item.get("flexColumns").and_then(|c| c.as_array())?;
    let title = runs_text(
        cols.first()
            .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
            .and_then(|r| r.get("text")),
    );
    if title.is_empty() {
        return None;
    }
    let meta = runs_text(
        cols.get(1)
            .and_then(|c| c.get("musicResponsiveListItemFlexColumnRenderer"))
            .and_then(|r| r.get("text")),
    );
    let artist = meta
        .split('•')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();

    let fixed_dur = item
        .get("fixedColumns")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("musicResponsiveListItemFixedColumnRenderer"))
        .and_then(|r| r.get("text"));
    let dur_text = runs_text(fixed_dur);
    let duration_sec = parse_duration(&dur_text);

    Some(YtmTrack {
        video_id,
        artist,
        title,
        duration_sec,
        thumb_url: extract_thumb(item),
    })
}

fn collect_tracks(val: &Value, out: &mut Vec<YtmTrack>, seen: &mut std::collections::HashSet<String>) {
    match val {
        Value::Object(map) => {
            if let Some(item) = map.get("musicResponsiveListItemRenderer")
                && let Some(t) = parse_list_item(item)
                && seen.insert(t.video_id.clone())
            {
                out.push(t);
                return;
            }
            for v in map.values() {
                collect_tracks(v, out, seen);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_tracks(v, out, seen);
            }
        }
        _ => {}
    }
}

fn collect_playlist_refs(val: &Value, out: &mut Vec<(String, String)>, seen: &mut std::collections::HashSet<String>) {
    match val {
        Value::Object(map) => {
            if let Some(card) = map.get("musicTwoRowItemRenderer")
                && let Some(bid) = card
                    .get("navigationEndpoint")
                    .and_then(|n| n.get("browseEndpoint"))
                    .and_then(|b| b.get("browseId"))
                    .and_then(|x| x.as_str())
                && bid.starts_with("VL")
                && bid != "VLLM"
                && seen.insert(bid.to_string())
            {
                let title = runs_text(card.get("title"));
                if !title.is_empty() {
                    out.push((bid.to_string(), title));
                }
                return;
            }
            for v in map.values() {
                collect_playlist_refs(v, out, seen);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_playlist_refs(v, out, seen);
            }
        }
        _ => {}
    }
}

fn fetch_account_name(ag: &ureq::Agent, cookie: &str, ua: &str) -> Result<String, String> {
    let body = json!({ "context": web_remix_context() });
    let resp = post_innertube(ag, "account/account_menu", cookie, ua, body)?;
    let name = resp
        .pointer("/actions/0/openPopupAction/popup/multiPageMenuRenderer/header/activeAccountHeaderRenderer/accountName/runs/0/text")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Google аккаунт".to_string());
    Ok(name)
}

pub fn sync_account(cookie: &str, user_agent: &str) -> Result<YtmCache, String> {
    let ua = if user_agent.trim().is_empty() {
        YTM_UA
    } else {
        user_agent.trim()
    };
    let ag = agent(15);
    let user_name = fetch_account_name(&ag, cookie, ua)?;

    // Liked music
    let mut likes = Vec::new();
    let mut seen_likes = std::collections::HashSet::new();
    let likes_body = json!({
        "context": web_remix_context(),
        "browseId": "FEmusic_liked_videos"
    });
    if let Ok(json) = post_innertube(&ag, "browse", cookie, ua, likes_body) {
        collect_tracks(&json, &mut likes, &mut seen_likes);
    }

    // User playlists
    let mut playlists = Vec::new();
    let pls_body = json!({
        "context": web_remix_context(),
        "browseId": "FEmusic_liked_playlists"
    });
    if let Ok(json) = post_innertube(&ag, "browse", cookie, ua, pls_body) {
        let mut refs = Vec::new();
        let mut seen_pls = std::collections::HashSet::new();
        collect_playlist_refs(&json, &mut refs, &mut seen_pls);
        for (bid, title) in refs.into_iter().take(12) {
            let body = json!({
                "context": web_remix_context(),
                "browseId": bid
            });
            if let Ok(pl_json) = post_innertube(&ag, "browse", cookie, ua, body) {
                let mut tracks = Vec::new();
                let mut seen_t = std::collections::HashSet::new();
                collect_tracks(&pl_json, &mut tracks, &mut seen_t);
                if !tracks.is_empty() {
                    let count = tracks.len();
                    playlists.push(YtmPlaylist {
                        browse_id: bid,
                        title,
                        count,
                        tracks,
                    });
                }
            }
        }
    }

    if likes.is_empty() && playlists.is_empty() {
        return Err("Вход выполнен, но библиотека YouTube Music пуста или недоступна".to_string());
    }

    let cache = YtmCache {
        user_name,
        user_agent: ua.to_string(),
        likes,
        playlists,
    };
    save_cache(&cache);
    Ok(cache)
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

pub fn cached_track_path(yt: &YtmTrack) -> Option<PathBuf> {
    let dir = crate::library::music_dir();
    let safe = sanitize_id(&yt.video_id);
    for ext in ["m4a", "mp3", "ogg"] {
        let p = dir.join(format!("ytm_{safe}.{ext}"));
        if p.exists() && fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 16_384 {
            return Some(p);
        }
    }
    None
}

fn download_direct(yt: &YtmTrack) -> Result<Track, String> {
    let dir = crate::library::music_dir();
    let _ = fs::create_dir_all(&dir);
    let safe = sanitize_id(&yt.video_id);

    if let Some(existing) = cached_track_path(yt) {
        return Ok(Track {
            path: existing,
            title: yt.title.clone(),
            artist: yt.artist.clone(),
            album: "YouTube Music".to_string(),
            duration_sec: yt.duration_sec,
            format: "AAC".to_string(),
            bitrate_kbps: None,
            sample_rate: None,
        });
    }

    let ag = agent(20);
    let body = json!({
        "context": {
            "client": {
                "clientName": "IOS",
                "clientVersion": "19.29.1",
                "deviceModel": "iPhone16,2",
                "hl": "ru",
                "gl": "RU"
            }
        },
        "videoId": yt.video_id,
        "contentCheckOk": true,
        "racyCheckOk": true
    });
    let resp = ag
        .post(&format!("{YTM_API_BASE}/player?prettyPrint=false"))
        .header("User-Agent", "com.google.ios.youtube/19.29.1 (iPhone16,2; U; CPU iOS 17_5_1 like Mac OS X;)")
        .header("Content-Type", "application/json")
        .send(body.to_string().as_str())
        .map_err(|e| format!("YTM player недоступен: {e}"))?;
    if resp.status().as_u16() >= 400 {
        return Err(format!("YTM player HTTP {}", resp.status().as_u16()));
    }
    let json: Value = resp
        .into_body()
        .read_json()
        .map_err(|e| format!("Ошибка JSON player: {e}"))?;

    let formats = json
        .pointer("/streamingData/adaptiveFormats")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "YouTube не вернул потоки аудио".to_string())?;

    let best = formats
        .iter()
        .filter_map(|f| {
            let mime = f.get("mimeType")?.as_str()?;
            if !mime.starts_with("audio/mp4") {
                return None;
            }
            let url = f.get("url")?.as_str()?;
            let br = f.get("bitrate").and_then(|v| v.as_u64()).unwrap_or(0);
            Some((br, url))
        })
        .max_by_key(|(br, _)| *br)
        .ok_or_else(|| "Нет прямого аудиопотока AAC/MP4".to_string())?;

    let (bitrate_bps, stream_url) = best;
    let dest = dir.join(format!("ytm_{safe}.m4a"));
    let tmp = dest.with_extension("part");
    let mut audio_resp = agent(90)
        .get(stream_url)
        .header("User-Agent", "com.google.ios.youtube/19.29.1 (iPhone16,2; U; CPU iOS 17_5_1 like Mac OS X;)")
        .call()
        .map_err(|e| format!("Ошибка загрузки с YouTube: {e}"))?;
    if audio_resp.status().as_u16() >= 400 {
        return Err(format!("YouTube CDN HTTP {}", audio_resp.status().as_u16()));
    }
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        if let Err(e) = std::io::copy(&mut audio_resp.body_mut().as_reader(), &mut f) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Ошибка записи аудио YT: {e}"));
        }
    }
    let size = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if size < 16_384 {
        let _ = fs::remove_file(&tmp);
        return Err("YouTube отдал пустой файл".to_string());
    }
    fs::rename(&tmp, &dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })?;

    let cover_path = dest.with_extension("jpg");
    if !cover_path.exists()
        && let Some(art_url) = yt.thumb_url.as_deref()
        && let Ok(r) = ag.get(art_url).call()
        && r.status().as_u16() == 200
        && let Ok(bytes) = r.into_body().read_to_vec()
        && bytes.len() > 256
    {
        let _ = fs::write(&cover_path, bytes);
    }

    Ok(Track {
        path: dest,
        title: yt.title.clone(),
        artist: yt.artist.clone(),
        album: "YouTube Music".to_string(),
        duration_sec: yt.duration_sec,
        format: "AAC".to_string(),
        bitrate_kbps: (bitrate_bps > 0).then_some((bitrate_bps / 1000) as u32),
        sample_rate: None,
    })
}

/// Downloads audio directly from YouTube Music; falls back to SC/Hitmo if blocked or unavailable.
pub fn resolve_and_download(yt: &YtmTrack, source: OnlineSource) -> Result<Track, String> {
    match download_direct(yt) {
        Ok(track) => return Ok(track),
        Err(err) => {
            eprintln!("AIzbik YTM direct fallback ({}): {err}", yt.video_id);
        }
    }
    crate::vk::resolve_meta_track(&yt.artist, &yt.title, yt.duration_sec, source)
}
