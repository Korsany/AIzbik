use crate::model::Track;
use crate::soundcloud::ScTrack;
use serde::Deserialize;
use std::fs;
use std::io;
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Deserialize)]
struct HitmoMeta {
    #[serde(default)]
    artist: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    img: String,
    #[serde(default)]
    id: String,
}

fn agent(timeout_secs: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(timeout_secs)))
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

fn parse_duration(s: &str) -> u64 {
    let mut parts = s.trim().split(':');
    let m: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let sec: u64 = parts.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    m * 60 + sec
}

fn stable_id(raw_id: &str, url: &str) -> u64 {
    if let Some(num) = raw_id
        .rsplit('-')
        .next()
        .and_then(|s| s.parse::<u64>().ok())
    {
        return num | (1u64 << 62);
    }
    let mut h: u64 = 0xcbf29ce484222325;
    for b in url.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h | (1u64 << 62)
}

pub fn search(query: &str, limit: usize) -> Result<Vec<ScTrack>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let url = format!("https://rus.hitmotop.com/search?q={}", url_encode(q));
    let html = agent(12)
        .get(&url)
        .header("User-Agent", UA)
        .header("Accept-Language", "ru-RU,ru;q=0.9")
        .call()
        .map_err(|e| format!("Hitmo недоступен: {e}"))?
        .into_body()
        .read_to_string()
        .map_err(|e| format!("Ошибка чтения Hitmo: {e}"))?;

    let mut out = Vec::new();
    let needle = "data-musmeta='";
    let mut rest = html.as_str();

    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        let Some(end) = after.find('\'') else {
            break;
        };
        let json_str = &after[..end];
        let chunk_after = &after[end + 1..];

        // Try to grab track__fulltime from the nearby card HTML
        let dur_sec = chunk_after
            .get(..1800.min(chunk_after.len()))
            .and_then(|s| {
                let p = s.find("track__fulltime")?;
                let sub = &s[p..];
                let gt = sub.find('>')?;
                let lt = sub[gt + 1..].find('<')?;
                Some(parse_duration(&sub[gt + 1..gt + 1 + lt]))
            })
            .unwrap_or(0);

        if let Ok(meta) = serde_json::from_str::<HitmoMeta>(json_str)
            && !meta.url.is_empty()
        {
            let art = if meta.img.is_empty() {
                None
            } else {
                Some(meta.img)
            };
            out.push(ScTrack {
                id: stable_id(&meta.id, &meta.url),
                title: meta.title.trim().to_string(),
                artist: meta.artist.trim().to_string(),
                duration_sec: dur_sec,
                artwork_small: art.clone(),
                artwork_large: art,
                transcoding_url: meta.url,
                is_progressive: true,
                is_mp4: false,
                track_authorization: String::new(),
                is_hitmo: true,
            });
            if out.len() >= limit {
                break;
            }
        }
        rest = chunk_after;
    }

    Ok(out)
}

pub fn download_and_cache(sc: &ScTrack) -> Result<Track, String> {
    let dir = crate::library::music_dir();
    let _ = fs::create_dir_all(&dir);
    let mp3_path = dir.join(format!("hm_{}.mp3", sc.id & !(1u64 << 62)));
    let cover_path = mp3_path.with_extension("jpg");

    if !mp3_path.exists() || fs::metadata(&mp3_path).map(|m| m.len()).unwrap_or(0) < 4096 {
        let mut resp = agent(90)
            .get(&sc.transcoding_url)
            .header("User-Agent", UA)
            .header("Referer", "https://rus.hitmotop.com/")
            .call()
            .map_err(|e| format!("Ошибка загрузки с Hitmo: {e}"))?;
        let tmp = mp3_path.with_extension("tmp");
        {
            let mut file = fs::File::create(&tmp)
                .map_err(|e| format!("Не удалось сохранить файл: {e}"))?;
            let mut reader = resp.body_mut().as_reader();
            io::copy(&mut reader, &mut file)
                .map_err(|e| format!("Ошибка записи MP3: {e}"))?;
        }
        let _ = fs::rename(&tmp, &mp3_path);
    }

    if !cover_path.exists()
        && let Some(art_url) = sc.artwork_large.as_deref()
        && let Ok(resp) = agent(15).get(art_url).header("User-Agent", UA).call()
        && let Ok(bytes) = resp.into_body().read_to_vec()
        && bytes.len() > 256
    {
        let _ = fs::write(&cover_path, bytes);
    }

    Ok(Track {
        path: mp3_path,
        title: sc.title.clone(),
        artist: sc.artist.clone(),
        album: "Hitmo".to_string(),
        duration_sec: sc.duration_sec,
        sample_rate: None,
        bitrate_kbps: Some(320),
        format: "MP3".to_string(),
    })
}
