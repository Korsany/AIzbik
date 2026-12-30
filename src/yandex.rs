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
    Some(YmTrack {
        id,
        album_id,
        artist,
        title,
        duration_sec,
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

/// Resolves a Yandex Music metadata track via SoundCloud and/or Hitmo.
pub fn resolve_and_download(ym: &YmTrack, source: OnlineSource) -> Result<Track, String> {
    crate::vk::resolve_meta_track(&ym.artist, &ym.title, ym.duration_sec, source)
}
