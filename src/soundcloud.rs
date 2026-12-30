use crate::library::data_dir;
use crate::model::Track;
use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

static CLIENT_ID: OnceLock<Mutex<Option<String>>> = OnceLock::new();

#[derive(Debug, Clone)]
pub struct ScTrack {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub duration_sec: u64,
    pub artwork_small: Option<String>,
    pub artwork_large: Option<String>,
    pub transcoding_url: String,
    pub is_progressive: bool,
    pub is_mp4: bool,
    pub track_authorization: String,
    pub is_hitmo: bool,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into()
}

fn cache_dir() -> PathBuf {
    crate::library::music_dir()
}

fn client_id_file() -> PathBuf {
    data_dir().join("sc_client_id.txt")
}

fn get_client_id(force_refresh: bool) -> Result<String, String> {
    let lock = CLIENT_ID.get_or_init(|| {
        let saved = fs::read_to_string(client_id_file())
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() >= 16);
        Mutex::new(saved)
    });

    if !force_refresh
        && let Ok(guard) = lock.lock()
        && let Some(id) = guard.as_ref()
    {
        return Ok(id.clone());
    }

    let fresh = scrape_client_id()?;
    let _ = fs::write(client_id_file(), &fresh);
    if let Ok(mut guard) = lock.lock() {
        *guard = Some(fresh.clone());
    }
    Ok(fresh)
}

fn scrape_client_id() -> Result<String, String> {
    let ag = agent();
    let html = ag
        .get("https://soundcloud.com")
        .header("User-Agent", UA)
        .call()
        .map_err(|e| format!("SoundCloud недоступен: {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Ошибка чтения SoundCloud: {e}"))?;

    let mut scripts = Vec::new();
    let mut rest = html.as_str();
    while let Some(pos) = rest.find("https://a-v2.sndcdn.com/assets/") {
        rest = &rest[pos..];
        if let Some(end) = rest.find('"') {
            let url = &rest[..end];
            if url.ends_with(".js") {
                scripts.push(url.to_string());
            }
            rest = &rest[end..];
        } else {
            break;
        }
    }

    for url in scripts.into_iter().rev().take(7) {
        let Ok(mut resp) = ag.get(&url).header("User-Agent", UA).call() else {
            continue;
        };
        let Ok(js) = resp.body_mut().read_to_string() else {
            continue;
        };
        if let Some(cid) = extract_client_id(&js) {
            return Ok(cid);
        }
    }

    Err("Не удалось получить публичный client_id SoundCloud".to_string())
}

fn extract_client_id(js: &str) -> Option<String> {
    for needle in ["client_id:\"", "client_id=\"", "client_id="] {
        let mut cur = js;
        while let Some(idx) = cur.find(needle) {
            cur = &cur[idx + needle.len()..];
            let cand: String = cur
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if cand.len() >= 20 && cand.len() <= 48 {
                return Some(cand);
            }
        }
    }
    None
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
struct SearchResp {
    #[serde(default)]
    collection: Vec<RawTrack>,
}

#[derive(Deserialize)]
struct RawTrack {
    id: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    duration: u64,
    #[serde(default)]
    full_duration: u64,
    #[serde(default)]
    policy: String,
    #[serde(default)]
    artwork_url: Option<String>,
    #[serde(default)]
    track_authorization: String,
    #[serde(default)]
    user: Option<RawUser>,
    #[serde(default)]
    media: Option<RawMedia>,
}

#[derive(Deserialize)]
struct RawUser {
    #[serde(default)]
    username: String,
    #[serde(default)]
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct RawMedia {
    #[serde(default)]
    transcodings: Vec<RawTranscoding>,
}

#[derive(Deserialize)]
struct RawTranscoding {
    url: String,
    #[serde(default)]
    snipped: bool,
    format: RawFormat,
}

#[derive(Deserialize)]
struct RawFormat {
    protocol: String,
    mime_type: String,
}

#[derive(Deserialize)]
struct StreamUrlResp {
    url: String,
}

pub fn search_tracks(query: &str) -> Result<Vec<ScTrack>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let cid = get_client_id(false)?;
    match search_with_cid(q, &cid) {
        Ok(list) => Ok(list),
        Err(err) if err.contains("401") || err.contains("403") => {
            let fresh = get_client_id(true)?;
            search_with_cid(q, &fresh)
        }
        Err(e) => Err(e),
    }
}

fn search_with_cid(query: &str, cid: &str) -> Result<Vec<ScTrack>, String> {
    let url = format!(
        "https://api-v2.soundcloud.com/search/tracks?q={}&client_id={}&limit=25",
        url_encode(query),
        cid
    );
    let ag = agent();
    let parsed: SearchResp = ag
        .get(&url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| format!("Ошибка поиска SoundCloud: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Ошибка ответа SoundCloud: {e}"))?;

    let mut out = Vec::new();
    for raw in parsed.collection {
        // Skip SoundCloud Go+ 30-second preview clips
        if raw.policy.eq_ignore_ascii_case("SNIP")
            || raw.policy.eq_ignore_ascii_case("BLOCK")
            || raw.duration < 35_000
            || (raw.full_duration > 0 && raw.duration.saturating_add(10_000) < raw.full_duration)
        {
            continue;
        }
        let Some(media) = raw.media else {
            continue;
        };
        let full_transcodings: Vec<&RawTranscoding> =
            media.transcodings.iter().filter(|t| !t.snipped).collect();
        // Prefer progressive MP3, then HLS AAC/MP4, then HLS MP3
        let chosen = full_transcodings
            .iter()
            .find(|t| t.format.protocol == "progressive")
            .or_else(|| {
                full_transcodings
                    .iter()
                    .find(|t| t.format.protocol == "hls" && t.format.mime_type.contains("mp4"))
            })
            .or_else(|| {
                full_transcodings
                    .iter()
                    .find(|t| t.format.protocol == "hls" && t.format.mime_type.contains("mpeg"))
            })
            .copied();
        let Some(tr) = chosen else {
            continue;
        };
        let art_raw = raw
            .artwork_url
            .or_else(|| raw.user.as_ref().and_then(|u| u.avatar_url.clone()));
        let artwork_large = art_raw
            .as_ref()
            .map(|u| u.replace("-large.", "-t500x500."));
        let artist = raw
            .user
            .map(|u| u.username)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "SoundCloud".to_string());

        out.push(ScTrack {
            id: raw.id,
            title: raw.title,
            artist,
            duration_sec: raw.duration / 1000,
            artwork_small: art_raw,
            artwork_large,
            transcoding_url: tr.url.clone(),
            is_progressive: tr.format.protocol == "progressive",
            is_mp4: tr.format.mime_type.contains("mp4"),
            track_authorization: raw.track_authorization,
            is_hitmo: false,
        });
    }
    Ok(out)
}

pub fn fetch_image_bytes(url: &str) -> Option<Vec<u8>> {
    let ag = agent();
    let mut resp = ag.get(url).header("User-Agent", UA).call().ok()?;
    let mut buf = Vec::new();
    std::io::Read::read_to_end(&mut resp.body_mut().as_reader(), &mut buf).ok()?;
    if buf.is_empty() { None } else { Some(buf) }
}

/// Downloads & caches an online track (SoundCloud or Hitmo) locally for instant seeking/EQ/waveform.
pub fn download_and_cache(sc: &ScTrack) -> Result<Track, String> {
    if sc.is_hitmo {
        return crate::hitmo::download_and_cache(sc);
    }
    let dir = cache_dir();
    let ext = if sc.is_mp4 { "m4a" } else { "mp3" };
    let audio_path = dir.join(format!("sc_{}.{ext}", sc.id));
    let cover_path = audio_path.with_extension("jpg");

    // Fetch cover art in parallel if not already cached
    let cover_handle = if !cover_path.exists()
        && let Some(art_url) = sc.artwork_large.clone().or_else(|| sc.artwork_small.clone())
    {
        let cp = cover_path.clone();
        Some(thread::spawn(move || {
            if let Some(bytes) = fetch_image_bytes(&art_url) {
                let _ = fs::write(&cp, bytes);
            }
        }))
    } else {
        None
    };

    if !audio_path.exists() || fs::metadata(&audio_path).map(|m| m.len()).unwrap_or(0) < 2048 {
        let cid = get_client_id(false)?;
        let res = download_audio_with_cid(sc, &cid, &audio_path);
        if let Err(err) = res {
            if err.contains("401") || err.contains("403") {
                let fresh = get_client_id(true)?;
                download_audio_with_cid(sc, &fresh, &audio_path)?;
            } else {
                return Err(err);
            }
        }
    }

    if let Some(h) = cover_handle {
        let _ = h.join();
    }

    Ok(Track {
        path: audio_path,
        title: sc.title.clone(),
        artist: sc.artist.clone(),
        album: "SoundCloud".to_string(),
        duration_sec: sc.duration_sec,
        format: ext.to_string(),
        bitrate_kbps: Some(if sc.is_mp4 { 160 } else { 128 }),
        sample_rate: Some(44_100),
    })
}

fn download_audio_with_cid(sc: &ScTrack, cid: &str, dest: &PathBuf) -> Result<(), String> {
    let ag = agent();
    let sep = if sc.transcoding_url.contains('?') { '&' } else { '?' };
    let resolve_url = format!(
        "{}{sep}client_id={cid}&track_authorization={}",
        sc.transcoding_url,
        url_encode(&sc.track_authorization)
    );
    let stream_info: StreamUrlResp = ag
        .get(&resolve_url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| format!("Не удалось получить поток: {e}"))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("Ошибка URL потока: {e}"))?;

    let tmp_path = dest.with_extension("part");
    if sc.is_progressive {
        let mut resp = ag
            .get(&stream_info.url)
            .header("User-Agent", UA)
            .call()
            .map_err(|e| format!("Ошибка загрузки трека: {e}"))?;
        let mut file = fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        std::io::copy(&mut resp.body_mut().as_reader(), &mut file).map_err(|e| e.to_string())?;
    } else {
        let m3u8 = ag
            .get(&stream_info.url)
            .header("User-Agent", UA)
            .call()
            .map_err(|e| format!("Ошибка плейлиста HLS: {e}"))?
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("Ошибка чтения HLS: {e}"))?;

        let mut urls: Vec<String> = Vec::new();
        for line in m3u8.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("#EXT-X-MAP:URI=\"")
                && let Some(end) = rest.find('"')
            {
                urls.push(rest[..end].to_string());
            } else if t.starts_with("http://") || t.starts_with("https://") {
                urls.push(t.to_string());
            }
        }
        if urls.is_empty() {
            return Err("Пустой HLS-поток".to_string());
        }

        // Download segments in parallel (up to 6 workers) while preserving exact order
        let total = urls.len();
        let results: Vec<Mutex<Option<Result<Vec<u8>, String>>>> =
            (0..total).map(|_| Mutex::new(None)).collect();
        let next_idx = std::sync::atomic::AtomicUsize::new(0);
        let workers = total.min(6);

        thread::scope(|s| {
            for _ in 0..workers {
                s.spawn(|| {
                    let ag_w = agent();
                    loop {
                        let i = next_idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= total {
                            break;
                        }
                        let seg_res = ag_w
                            .get(&urls[i])
                            .header("User-Agent", UA)
                            .call()
                            .map_err(|e| format!("Ошибка сегмента {i}: {e}"))
                            .and_then(|mut r| {
                                let mut buf = Vec::new();
                                std::io::Read::read_to_end(&mut r.body_mut().as_reader(), &mut buf)
                                    .map_err(|e| e.to_string())?;
                                Ok(buf)
                            });
                        if let Ok(mut slot) = results[i].lock() {
                            *slot = Some(seg_res);
                        }
                    }
                });
            }
        });

        let mut file = fs::File::create(&tmp_path).map_err(|e| e.to_string())?;
        for slot in results {
            let chunk = slot
                .into_inner()
                .ok()
                .flatten()
                .ok_or_else(|| "Прервана загрузка сегмента".to_string())??;
            file.write_all(&chunk).map_err(|e| e.to_string())?;
        }
    }

    fs::rename(&tmp_path, dest).map_err(|e| e.to_string())?;
    Ok(())
}
