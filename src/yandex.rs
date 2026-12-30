use crate::library::data_dir;
use crate::model::{OnlineSource, Track};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

pub const YM_OAUTH_URL: &str =
    "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d";
const YM_API_BASE: &str = "https://api.music.yandex.net";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YmTrack {
    pub id: String,
    #[serde(default)]
    pub album_id: Option<String>,
    pub artist: String,
    pub title: String,
    pub duration_sec: u64,
    #[serde(default)]
    pub cover_uri: Option<String>,
}

impl YmTrack {
    pub fn key(&self) -> String {
        format!("ym_{}", self.id)
    }

    pub fn rotor_id(&self) -> String {
        match self.album_id.as_deref() {
            Some(a) if !a.is_empty() => format!("{}:{a}", self.id),
            _ => self.id.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YmPlaylist {
    pub kind: i64,
    pub title: String,
    pub count: usize,
    #[serde(default)]
    pub tracks: Vec<YmTrack>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct YmCache {
    pub user_id: i64,
    pub user_name: String,
    #[serde(default)]
    pub likes: Vec<YmTrack>,
    #[serde(default)]
    pub playlists: Vec<YmPlaylist>,
    #[serde(default)]
    pub wave: Vec<YmTrack>,
    #[serde(default)]
    pub wave_batch_id: Option<String>,
}

fn cache_path() -> PathBuf {
    data_dir().join("yandex_cache.json")
}

pub fn load_cache() -> YmCache {
    fs::read_to_string(cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_cache(cache: &YmCache) {
    if let Ok(json) = serde_json::to_string(cache) {
        let _ = fs::write(cache_path(), json);
    }
}

pub fn clear_cache() {
    let _ = fs::remove_file(cache_path());
}

/// Extracts a Yandex Music OAuth token from a pasted redirect URL (`#access_token=...`),
/// `Authorization: OAuth ...` header, or bare token string.
pub fn extract_token(raw: &str) -> Option<String> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    if let Some(pos) = s.find("access_token=") {
        let after = &s[pos + "access_token=".len()..];
        let tok: String = after
            .chars()
            .take_while(|&c| c != '&' && c != '#' && c != '"' && c != '\'' && !c.is_whitespace())
            .collect();
        if tok.len() >= 16 {
            return Some(tok);
        }
        return None;
    }

    let stripped = s
        .trim_start_matches("Authorization:")
        .trim_start_matches("authorization:")
        .trim()
        .trim_start_matches("OAuth ")
        .trim_start_matches("oauth ")
        .trim_matches(['"', '\'', ' ']);
    if stripped.len() >= 16 && !stripped.contains(' ') && !stripped.contains("remixsid") {
        Some(stripped.to_string())
    } else {
        None
    }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .new_agent()
}

fn get_json(ag: &ureq::Agent, url: &str, token: &str) -> Result<Value, String> {
    let resp = ag
        .get(url)
        .header("Authorization", &format!("OAuth {token}"))
        .header("Accept-Language", "ru")
        .header("X-Yandex-Music-Client", "YandexMusicAndroid/24023621")
        .call()
        .map_err(|e| format!("Яндекс Музыка недоступна: {e}"))?;

    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Err("Токен Яндекс Музыки недействителен или истёк — войди заново".to_string());
    }
    if status >= 400 {
        return Err(format!("Ошибка Яндекс API (HTTP {status})"));
    }
    resp.into_body()
        .read_json::<Value>()
        .map_err(|e| format!("Ошибка JSON Яндекс API: {e}"))
}

fn post_form_json(ag: &ureq::Agent, url: &str, token: &str, form: &str) -> Result<Value, String> {
    let resp = ag
        .post(url)
        .header("Authorization", &format!("OAuth {token}"))
        .header("Accept-Language", "ru")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("X-Yandex-Music-Client", "YandexMusicAndroid/24023621")
        .send(form)
        .map_err(|e| format!("Яндекс Музыка недоступна: {e}"))?;

    let status = resp.status().as_u16();
    if status == 401 || status == 403 {
        return Err("Токен Яндекс Музыки недействителен или истёк — войди заново".to_string());
    }
    if status >= 400 {
        return Err(format!("Ошибка Яндекс API (HTTP {status})"));
    }
    resp.into_body()
        .read_json::<Value>()
        .map_err(|e| format!("Ошибка JSON Яндекс API: {e}"))
}

fn parse_ym_track(v: &Value) -> Option<YmTrack> {
    let id_val = v.get("id")?;
    let id = if let Some(s) = id_val.as_str() {
        s.to_string()
    } else if let Some(n) = id_val.as_i64() {
        n.to_string()
    } else {
        return None;
    };
    let title = v.get("title")?.as_str()?.trim().to_string();
    if title.is_empty() {
        return None;
    }
    let artist = v
        .get("artists")
        .and_then(|a| a.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("name").and_then(|n| n.as_str()))
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let duration_sec = v
        .get("durationMs")
        .and_then(|d| d.as_u64())
        .map(|ms| ms / 1000)
        .unwrap_or(0);
    let album_id = v
        .get("albums")
        .and_then(|a| a.as_array())
        .and_then(|arr| arr.first())
        .and_then(|al| al.get("id"))
        .and_then(|x| {
            x.as_str()
                .map(|s| s.to_string())
                .or_else(|| x.as_i64().map(|n| n.to_string()))
        });
    let cover_uri = v
        .get("coverUri")
        .or_else(|| {
            v.get("albums")
                .and_then(|a| a.as_array())
                .and_then(|arr| arr.first())
                .and_then(|al| al.get("coverUri"))
        })
        .and_then(|x| x.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Some(YmTrack {
        id,
        album_id,
        artist,
        title,
        duration_sec,
        cover_uri,
    })
}

fn fetch_account(ag: &ureq::Agent, token: &str) -> Result<(i64, String), String> {
    let json = get_json(ag, &format!("{YM_API_BASE}/account/status"), token)?;
    let acc = json
        .get("result")
        .and_then(|r| r.get("account"))
        .ok_or_else(|| "Не удалось получить профиль Яндекс".to_string())?;
    let uid = acc
        .get("uid")
        .and_then(|v| v.as_i64())
        .filter(|&id| id > 0)
        .ok_or_else(|| "Не удалось определить uid Яндекс".to_string())?;
    let name = acc
        .get("displayName")
        .or_else(|| acc.get("fullName"))
        .or_else(|| acc.get("login"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Яндекс id{uid}"));
    Ok((uid, name))
}

fn fetch_likes(ag: &ureq::Agent, token: &str, uid: i64) -> Result<Vec<YmTrack>, String> {
    let json = get_json(ag, &format!("{YM_API_BASE}/users/{uid}/likes/tracks"), token)?;
    let Some(items) = json
        .get("result")
        .and_then(|r| r.get("library"))
        .and_then(|l| l.get("tracks"))
        .and_then(|t| t.as_array())
    else {
        return Ok(Vec::new());
    };

    let ids: Vec<String> = items
        .iter()
        .take(400)
        .filter_map(|it| {
            let tid = it.get("id").and_then(|x| {
                x.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| x.as_i64().map(|n| n.to_string()))
            })?;
            let aid = it.get("albumId").and_then(|x| {
                x.as_str()
                    .map(|s| s.to_string())
                    .or_else(|| x.as_i64().map(|n| n.to_string()))
            });
            Some(match aid {
                Some(a) => format!("{tid}:{a}"),
                None => tid,
            })
        })
        .collect();

    let mut out = Vec::with_capacity(ids.len());
    for chunk in ids.chunks(100) {
        let form = format!("track-ids={}", chunk.join(","));
        let Ok(resp) = post_form_json(ag, &format!("{YM_API_BASE}/tracks"), token, &form) else {
            break;
        };
        if let Some(arr) = resp.get("result").and_then(|r| r.as_array()) {
            for t in arr {
                if let Some(yt) = parse_ym_track(t) {
                    out.push(yt);
                }
            }
        }
    }
    Ok(out)
}

fn fetch_playlists(ag: &ureq::Agent, token: &str, uid: i64) -> Vec<YmPlaylist> {
    let Ok(json) = get_json(
        ag,
        &format!("{YM_API_BASE}/users/{uid}/playlists/list"),
        token,
    ) else {
        return Vec::new();
    };
    let Some(list) = json.get("result").and_then(|r| r.as_array()) else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for item in list.iter().take(15) {
        let Some(kind) = item.get("kind").and_then(|v| v.as_i64()) else {
            continue;
        };
        let title = item
            .get("title")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Плейлист {kind}"));
        let Ok(pl_json) = get_json(
            ag,
            &format!("{YM_API_BASE}/users/{uid}/playlists/{kind}"),
            token,
        ) else {
            continue;
        };
        let tracks: Vec<YmTrack> = pl_json
            .get("result")
            .and_then(|r| r.get("tracks"))
            .and_then(|t| t.as_array())
            .map(|arr| {
                arr.iter()
                    .take(300)
                    .filter_map(|entry| entry.get("track").and_then(parse_ym_track))
                    .collect()
            })
            .unwrap_or_default();
        if !tracks.is_empty() {
            let count = tracks.len();
            out.push(YmPlaylist {
                kind,
                title,
                count,
                tracks,
            });
        }
    }
    out
}

/// Fetches a batch of tracks from «Моя волна» (`rotor/station/user:onyourwave/tracks`).
pub fn fetch_wave(
    token: &str,
    queue_last_id: Option<&str>,
) -> Result<(Option<String>, Vec<YmTrack>), String> {
    let ag = agent();
    let url = match queue_last_id {
        Some(q) if !q.is_empty() => {
            format!("{YM_API_BASE}/rotor/station/user:onyourwave/tracks?settings2=true&queue={q}")
        }
        _ => format!("{YM_API_BASE}/rotor/station/user:onyourwave/tracks?settings2=true"),
    };
    let json = get_json(&ag, &url, token)?;
    let res = json
        .get("result")
        .ok_or_else(|| "Пустой ответ от «Моей волны»".to_string())?;
    let batch_id = res
        .get("batchId")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let tracks: Vec<YmTrack> = res
        .get("sequence")
        .and_then(|s| s.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| entry.get("track").and_then(parse_ym_track))
                .collect()
        })
        .unwrap_or_default();
    Ok((batch_id, tracks))
}

/// Best-effort feedback to tune «Моя волна» (`trackStarted`, `skip`, `trackFinished`).
pub fn send_wave_feedback(token: &str, batch_id: Option<&str>, rotor_track_id: &str, kind: &str) {
    let token = token.to_string();
    let batch_id = batch_id.map(|s| s.to_string());
    let tid = rotor_track_id.to_string();
    let kind = kind.to_string();
    std::thread::spawn(move || {
        let ag = agent();
        let url = match batch_id {
            Some(ref b) => format!(
                "{YM_API_BASE}/rotor/station/user:onyourwave/feedback?batch-id={b}"
            ),
            None => format!("{YM_API_BASE}/rotor/station/user:onyourwave/feedback"),
        };
        let body = serde_json::json!({
            "type": kind,
            "trackId": tid,
        });
        let _ = ag
            .post(&url)
            .header("Authorization", &format!("OAuth {token}"))
            .header("Content-Type", "application/json")
            .header("X-Yandex-Music-Client", "YandexMusicAndroid/24023621")
            .send(body.to_string().as_str());
    });
}

/// Adds or removes a track from «Мне нравится» directly on Yandex Music servers.
pub fn set_track_liked(token: &str, uid: i64, rotor_track_id: &str, liked: bool) -> Result<(), String> {
    let ag = agent();
    let action = if liked { "add-multiple" } else { "remove" };
    let url = format!("{YM_API_BASE}/users/{uid}/likes/tracks/{action}");
    let form = format!("track-ids={rotor_track_id}");
    let _ = post_form_json(&ag, &url, token, &form)?;
    Ok(())
}

/// Validates Yandex OAuth token and fetches «Мне нравится», playlists, and initial «Моя волна».
pub fn sync_account(token: &str) -> Result<YmCache, String> {
    let ag = agent();
    let (uid, user_name) = fetch_account(&ag, token)?;
    let likes = fetch_likes(&ag, token, uid).unwrap_or_default();
    let playlists = fetch_playlists(&ag, token, uid);
    let (wave_batch_id, wave) = fetch_wave(token, None).unwrap_or((None, Vec::new()));

    let cache = YmCache {
        user_id: uid,
        user_name,
        likes,
        playlists,
        wave,
        wave_batch_id,
    };
    save_cache(&cache);
    Ok(cache)
}

/// Minimal pure-Rust MD5 (RFC 1321) used solely to sign Yandex Music `download-info` URLs.
fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501,
        0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821,
        0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8,
        0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a,
        0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
        0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665,
        0xf4292244, 0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(tmp.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = String::with_capacity(32);
    for w in [a0, b0, c0, d0] {
        for byte in w.to_le_bytes() {
            use std::fmt::Write;
            let _ = write!(&mut out, "{byte:02x}");
        }
    }
    out
}

fn xml_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim())
}

fn sanitize_id(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}

pub fn cached_track_path(ym: &YmTrack) -> Option<PathBuf> {
    let dir = crate::library::music_dir();
    let safe = sanitize_id(&ym.id);
    for ext in ["mp3", "m4a"] {
        let p = dir.join(format!("ym_{safe}.{ext}"));
        if p.exists() && fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 16_384 {
            return Some(p);
        }
    }
    None
}

fn download_direct(ym: &YmTrack, token: &str) -> Result<Track, String> {
    let dir = crate::library::music_dir();
    let _ = fs::create_dir_all(&dir);
    let safe = sanitize_id(&ym.id);

    if let Some(existing) = cached_track_path(ym) {
        let fmt = if existing.extension().and_then(|e| e.to_str()) == Some("m4a") {
            "AAC"
        } else {
            "MP3"
        };
        return Ok(Track {
            path: existing,
            title: ym.title.clone(),
            artist: ym.artist.clone(),
            album: "Яндекс Музыка".to_string(),
            duration_sec: ym.duration_sec,
            format: fmt.to_string(),
            bitrate_kbps: None,
            sample_rate: None,
        });
    }

    let ag = agent();
    let info_json = get_json(
        &ag,
        &format!("{YM_API_BASE}/tracks/{}/download-info", ym.id),
        token,
    )?;
    let list = info_json
        .get("result")
        .and_then(|r| r.as_array())
        .ok_or_else(|| "Пустой список download-info Яндекса".to_string())?;

    // Prefer non-preview mp3 with highest bitrate, fallback to non-preview aac
    let best = list
        .iter()
        .filter(|e| !e.get("preview").and_then(|v| v.as_bool()).unwrap_or(false))
        .filter_map(|e| {
            let codec = e.get("codec").and_then(|v| v.as_str())?;
            let url = e.get("downloadInfoUrl").and_then(|v| v.as_str())?;
            let br = e.get("bitrateInKbps").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let codec_rank = match codec {
                "mp3" => 2u32,
                "aac" => 1u32,
                _ => 0u32,
            };
            if codec_rank == 0 {
                return None;
            }
            Some((codec_rank, br, codec, url))
        })
        .max_by_key(|(cr, br, _, _)| (*cr, *br))
        .ok_or_else(|| "Яндекс отдал только превью (нужен Яндекс Плюс)".to_string())?;

    let (_, bitrate_kbps, codec, info_url) = best;
    let xml_resp = ag
        .get(info_url)
        .header("Authorization", &format!("OAuth {token}"))
        .header("X-Yandex-Music-Client", "YandexMusicAndroid/24023621")
        .call()
        .map_err(|e| format!("Ошибка download-info XML: {e}"))?;
    if xml_resp.status().as_u16() >= 400 {
        return Err(format!("download-info XML HTTP {}", xml_resp.status().as_u16()));
    }
    let xml = xml_resp
        .into_body()
        .read_to_string()
        .map_err(|e| format!("Ошибка чтения XML: {e}"))?;

    let host = xml_tag(&xml, "host").ok_or_else(|| "Нет <host> в XML Яндекса".to_string())?;
    let path = xml_tag(&xml, "path").ok_or_else(|| "Нет <path> в XML Яндекса".to_string())?;
    let ts = xml_tag(&xml, "ts").ok_or_else(|| "Нет <ts> в XML Яндекса".to_string())?;
    let s = xml_tag(&xml, "s").ok_or_else(|| "Нет <s> в XML Яндекса".to_string())?;
    let path_trimmed = path.strip_prefix('/').unwrap_or(path);
    let sign = md5_hex(format!("XGRlBW9FXlekgbPrRHuSiA{path_trimmed}{s}").as_bytes());
    let file_url = format!("https://{host}/get-{codec}/{sign}/{ts}/{path_trimmed}");

    let ext = if codec == "aac" { "m4a" } else { "mp3" };
    let dest = dir.join(format!("ym_{safe}.{ext}"));
    let tmp = dest.with_extension("part");
    let dl_agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut audio_resp = dl_agent
        .get(&file_url)
        .header("Authorization", &format!("OAuth {token}"))
        .header("X-Yandex-Music-Client", "YandexMusicAndroid/24023621")
        .call()
        .map_err(|e| format!("Ошибка загрузки с Яндекса: {e}"))?;
    if audio_resp.status().as_u16() >= 400 {
        return Err(format!("Яндекс CDN HTTP {}", audio_resp.status().as_u16()));
    }
    {
        let mut f = fs::File::create(&tmp)
            .map_err(|e| format!("Не удалось создать файл: {e}"))?;
        if let Err(e) = std::io::copy(&mut audio_resp.body_mut().as_reader(), &mut f) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Ошибка записи аудио Яндекса: {e}"));
        }
    }
    let size = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if size < 16_384 {
        let _ = fs::remove_file(&tmp);
        return Err("Яндекс отдал слишком маленький файл".to_string());
    }
    fs::rename(&tmp, &dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Не удалось сохранить файл: {e}")
    })?;

    // Sidecar cover art
    let cover_path = dest.with_extension("jpg");
    if !cover_path.exists()
        && let Some(uri) = ym.cover_uri.as_deref()
    {
        let art_url = format!("https://{}", uri.replace("%%", "400x400"));
        if let Ok(r) = ag.get(&art_url).call()
            && r.status().as_u16() == 200
            && let Ok(bytes) = r.into_body().read_to_vec()
            && bytes.len() > 256
        {
            let _ = fs::write(&cover_path, bytes);
        }
    }

    Ok(Track {
        path: dest,
        title: ym.title.clone(),
        artist: ym.artist.clone(),
        album: "Яндекс Музыка".to_string(),
        duration_sec: ym.duration_sec,
        format: if codec == "aac" { "AAC" } else { "MP3" }.to_string(),
        bitrate_kbps: (bitrate_kbps > 0).then_some(bitrate_kbps),
        sample_rate: None,
    })
}

/// Downloads audio directly from Yandex Music; falls back to SC/Hitmo if unavailable (e.g., no Plus).
pub fn resolve_and_download(
    ym: &YmTrack,
    token: &str,
    source: OnlineSource,
) -> Result<Track, String> {
    if !token.trim().is_empty() {
        match download_direct(ym, token.trim()) {
            Ok(track) => return Ok(track),
            Err(err) => {
                eprintln!("AIzbik YM direct fallback ({}): {err}", ym.id);
            }
        }
    }
    crate::vk::resolve_meta_track(&ym.artist, &ym.title, ym.duration_sec, source)
}
