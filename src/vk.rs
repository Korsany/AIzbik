use crate::library::data_dir;
use crate::model::{OnlineSource, Track};
use crate::soundcloud::{self, ScTrack};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use ureq::ResponseExt;

pub const VK_WEB_URL: &str = "https://vk.ru";
const VK_UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VkTrack {
    pub id: i64,
    pub owner_id: i64,
    pub artist: String,
    pub title: String,
    pub duration_sec: u64,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub action_hash: String,
    #[serde(default)]
    pub url_hash: String,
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
    #[serde(default)]
    pub user_agent: String,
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

fn is_cookie_attr(key_low: &str) -> bool {
    matches!(
        key_low,
        "path"
            | "domain"
            | "expires"
            | "max-age"
            | "samesite"
            | "secure"
            | "httponly"
            | "priority"
            | "partitioned"
    )
}

fn strip_shell_quotes(s: &str) -> String {
    let t = s.trim();
    if let Some(inner) = t.strip_prefix("$'").and_then(|x| x.strip_suffix('\'')) {
        return inner
            .replace("\\'", "'")
            .replace("\\\"", "\"")
            .replace("\\\\", "\\");
    }
    if let Some(inner) = t.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        return inner.replace("'\\''", "'");
    }
    if let Some(inner) = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        return inner.replace("\\\"", "\"").replace("\\\\", "\\");
    }
    t.to_string()
}

/// Tokenizes a pasted `Copy as cURL` command (supports POSIX `'...'`, `$'...'`, `"..."`, and `\r\n` line continuations).
pub(crate) fn parse_curl_headers(raw: &str) -> (Option<String>, Option<String>) {
    let normalized = raw.replace("\\\r\n", " ").replace("\\\n", " ").replace("^\n", " ");
    let chars: Vec<char> = normalized.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let mut tok = String::new();
        while i < chars.len() && !chars[i].is_whitespace() {
            if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '\'' {
                tok.push('$');
                tok.push('\'');
                i += 2;
                while i < chars.len() {
                    let c = chars[i];
                    tok.push(c);
                    i += 1;
                    if c == '\\' && i < chars.len() {
                        tok.push(chars[i]);
                        i += 1;
                    } else if c == '\'' {
                        break;
                    }
                }
            } else if chars[i] == '\'' || chars[i] == '"' {
                let q = chars[i];
                tok.push(q);
                i += 1;
                while i < chars.len() {
                    let c = chars[i];
                    tok.push(c);
                    i += 1;
                    if q == '"' && c == '\\' && i < chars.len() {
                        tok.push(chars[i]);
                        i += 1;
                    } else if c == q {
                        break;
                    }
                }
            } else {
                tok.push(chars[i]);
                i += 1;
            }
        }
        tokens.push(strip_shell_quotes(&tok));
    }

    let mut cookie = None;
    let mut ua = None;
    let mut idx = 0;
    while idx < tokens.len() {
        let t = tokens[idx].as_str();
        if (t == "-H" || t == "--header") && idx + 1 < tokens.len() {
            let h = &tokens[idx + 1];
            if let Some((k, v)) = h.split_once(':') {
                let kl = k.trim().to_ascii_lowercase();
                if kl == "cookie" {
                    cookie = Some(v.trim().to_string());
                } else if kl == "user-agent" {
                    ua = Some(v.trim().to_string());
                }
            }
            idx += 2;
            continue;
        }
        if (t == "-b" || t == "--cookie") && idx + 1 < tokens.len() {
            cookie = Some(tokens[idx + 1].trim().to_string());
            idx += 2;
            continue;
        }
        if (t == "-A" || t == "--user-agent") && idx + 1 < tokens.len() {
            ua = Some(tokens[idx + 1].trim().to_string());
            idx += 2;
            continue;
        }
        idx += 1;
    }
    (cookie, ua)
}

/// Extracts `(cookie_header, optional_user_agent)` from a `Copy as cURL` command,
/// full `Cookie:` header, or plain `remixsid` value.
pub fn extract_session(raw: &str) -> Option<(String, Option<String>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("curl ") || trimmed.starts_with("curl\n") || trimmed.starts_with("curl\r") {
        let (cookie_opt, ua_opt) = parse_curl_headers(trimmed);
        let cookie_raw = cookie_opt?;
        let cookie = extract_cookie(&cookie_raw)?;
        let ua = ua_opt.filter(|s| !s.is_empty());
        return Some((cookie, ua));
    }
    extract_cookie(trimmed).map(|c| (c, None))
}

/// Normalizes a pasted `remixsid` value or full `Cookie:` header into a clean cookie string,
/// preserving all valid companion cookies (VK checks `remixnsid`, `remixua`, `p`, etc.).
pub fn extract_cookie(raw: &str) -> Option<String> {
    let s = raw
        .trim()
        .trim_start_matches("Cookie:")
        .trim_start_matches("cookie:")
        .trim();
    if s.is_empty() {
        return None;
    }

    if s.contains("remixsid=") {
        let mut parts: Vec<(String, String)> = Vec::new();
        let mut has_valid_sid = false;
        for pair in s.split(';') {
            let p = pair.trim();
            let Some((k, v)) = p.split_once('=') else {
                continue;
            };
            let k = k.trim();
            let v = v.trim();
            if k.is_empty()
                || v.is_empty()
                || v == "DELETED"
                || k.chars().any(|c| c.is_control() || c.is_whitespace())
                || v.chars().any(|c| c.is_control())
                || is_cookie_attr(&k.to_ascii_lowercase())
            {
                continue;
            }
            if k == "remixsid" {
                if v.len() >= 16 {
                    has_valid_sid = true;
                } else {
                    continue;
                }
            }
            if let Some(existing) = parts.iter_mut().find(|(ek, _)| ek == k) {
                if existing.1.len() < v.len() {
                    existing.1 = v.to_string();
                }
            } else {
                parts.push((k.to_string(), v.to_string()));
            }
        }
        if has_valid_sid {
            let joined = parts
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            return Some(joined);
        }
        return None;
    }

    // Plain remixsid value pasted directly
    let val = s.trim_matches(['"', '\'', ' ', ';']);
    if val.len() >= 16 && !val.contains(' ') && !val.contains("access_token") {
        Some(format!("remixsid={val}"))
    } else {
        None
    }
}

/// Windows-1251 -> UTF-8 decoder (VK's `al_audio.php` returns `charset=windows-1251`).
fn decode_win1251(bytes: &[u8]) -> String {
    // Upper 128 bytes mapping for Windows-1251
    const MAP: [char; 128] = [
        '\u{0402}', '\u{0403}', '\u{201A}', '\u{0453}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
        '\u{20AC}', '\u{2030}', '\u{0409}', '\u{2039}', '\u{040A}', '\u{040C}', '\u{040B}', '\u{040F}',
        '\u{0452}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
        ' ',        '\u{2122}', '\u{0459}', '\u{203A}', '\u{045A}', '\u{045C}', '\u{045B}', '\u{045F}',
        '\u{00A0}', '\u{040E}', '\u{045E}', '\u{0408}', '\u{00A4}', '\u{0490}', '\u{00A6}', '\u{00A7}',
        '\u{0401}', '\u{00A9}', '\u{0404}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{0407}',
        '\u{00B0}', '\u{00B1}', '\u{0406}', '\u{0456}', '\u{0491}', '\u{00B5}', '\u{00B6}', '\u{00B7}',
        '\u{0451}', '\u{2116}', '\u{0454}', '\u{00BB}', '\u{0458}', '\u{0405}', '\u{0455}', '\u{0457}',
        '\u{0410}', '\u{0411}', '\u{0412}', '\u{0413}', '\u{0414}', '\u{0415}', '\u{0416}', '\u{0417}',
        '\u{0418}', '\u{0419}', '\u{041A}', '\u{041B}', '\u{041C}', '\u{041D}', '\u{041E}', '\u{041F}',
        '\u{0420}', '\u{0421}', '\u{0422}', '\u{0423}', '\u{0424}', '\u{0425}', '\u{0426}', '\u{0427}',
        '\u{0428}', '\u{0429}', '\u{042A}', '\u{042B}', '\u{042C}', '\u{042D}', '\u{042E}', '\u{042F}',
        '\u{0430}', '\u{0431}', '\u{0432}', '\u{0433}', '\u{0434}', '\u{0435}', '\u{0436}', '\u{0437}',
        '\u{0438}', '\u{0439}', '\u{043A}', '\u{043B}', '\u{043C}', '\u{043D}', '\u{043E}', '\u{043F}',
        '\u{0440}', '\u{0441}', '\u{0442}', '\u{0443}', '\u{0444}', '\u{0445}', '\u{0446}', '\u{0447}',
        '\u{0448}', '\u{0449}', '\u{044A}', '\u{044B}', '\u{044C}', '\u{044D}', '\u{044E}', '\u{044F}',
    ];
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        if b < 128 {
            out.push(b as char);
        } else {
            out.push(MAP[(b - 128) as usize]);
        }
    }
    out
}

fn decode_vk_body(bytes: &[u8], content_type: &str) -> String {
    let ct = content_type.to_lowercase();
    if ct.contains("1251") {
        return decode_win1251(bytes);
    }
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => decode_win1251(bytes),
    }
}

fn decode_html_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp..];
        if let Some(semi) = after.find(';').filter(|&i| i <= 10) {
            let ent = &after[1..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .max_redirects(8)
        .http_status_as_error(false)
        .build()
        .new_agent()
}

fn cookie_meta(cookie: &str) -> (usize, bool) {
    let mut count = 0usize;
    let mut has_nsid = false;
    for pair in cookie.split(';') {
        let p = pair.trim();
        if let Some((k, v)) = p.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() && !v.is_empty() {
                count += 1;
                if k == "remixnsid" {
                    has_nsid = true;
                }
            }
        }
    }
    (count, has_nsid)
}

fn short_uri(uri: &str) -> String {
    let no_scheme = uri
        .strip_prefix("https://")
        .or_else(|| uri.strip_prefix("http://"))
        .unwrap_or(uri);
    no_scheme.split('?').next().unwrap_or(no_scheme).to_string()
}

fn extract_user_id(html: &str) -> Option<i64> {
    if let Some(id) = find_first_i64(
        html,
        &[
            "\"viewer_id\":",
            "\"user_id\":",
            "\"userId\":",
            "\"uid\":",
            "vk.id=",
            "vk.id = ",
            "data-uid=\"",
            "data-user-id=\"",
            "/audios",
            "id: ",
        ],
    ) {
        return Some(id);
    }
    // Mobile/SPA JSON often embeds `"vk":{"id":12345` or `"profile":{"id":12345`
    for prefix in ["\"vk\":{\"id\":", "\"profile\":{\"id\":", "\"me\":{\"id\":"] {
        if let Some(pos) = html.find(prefix) {
            let after = &html[pos + prefix.len()..];
            let digits: String = after
                .chars()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if digits.len() >= 4
                && let Ok(v) = digits.parse::<i64>()
                && v > 0
            {
                return Some(v);
            }
        }
    }
    None
}

fn extract_user_name(html: &str, uid: i64) -> String {
    find_between(html, "class=\"top_profile_name\">", "<")
        .or_else(|| find_between(html, "class=\"ip_user_link\">", "<"))
        .or_else(|| find_between(html, "\"first_name\":\"", "\""))
        .or_else(|| find_between(html, "\"name\":\"", "\""))
        .map(|s| decode_html_entities(s.trim()))
        .filter(|s| !s.is_empty() && s.len() < 64)
        .unwrap_or_else(|| format!("VK id{uid}"))
}

fn fetch_user_profile(cookie: &str, ua: &str) -> Result<(i64, String), String> {
    let ag = agent();
    let urls = [
        ("feed", "https://vk.ru/feed"),
        ("m.feed", "https://m.vk.ru/feed"),
        ("m.audio", "https://m.vk.ru/audio"),
        ("audio", "https://vk.ru/audio"),
    ];
    let mut diag = Vec::new();
    let mut network_err = None;

    for (tag, url) in urls {
        let resp = match ag
            .get(url)
            .header("User-Agent", ua)
            .header("Cookie", cookie)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "ru-RU,ru;q=0.9,en-US;q=0.8,en;q=0.7")
            .header("Upgrade-Insecure-Requests", "1")
            .header("Sec-Fetch-Dest", "document")
            .header("Sec-Fetch-Mode", "navigate")
            .header("Sec-Fetch-Site", "none")
            .header("Sec-Fetch-User", "?1")
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                diag.push(format!("{tag}:err"));
                network_err = Some(e.to_string());
                continue;
            }
        };

        let status = resp.status().as_u16();
        let final_uri = short_uri(&resp.get_uri().to_string());
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = match resp.into_body().read_to_vec() {
            Ok(b) => b,
            Err(_) => {
                diag.push(format!("{tag}:{status}:read_err"));
                continue;
            }
        };
        let html = decode_vk_body(&bytes, &ct);
        let on_login = final_uri.contains("login.vk.")
            || final_uri.contains("id.vk.")
            || final_uri.contains("oauth.vk.")
            || final_uri.contains("/login");

        if status == 200 && !on_login {
            if let Some(uid) = extract_user_id(&html) {
                let name = extract_user_name(&html, uid);
                return Ok((uid, name));
            }
        }
        diag.push(format!("{tag}:{status} {final_uri} {}B", bytes.len()));
    }

    let (count, has_nsid) = cookie_meta(cookie);
    if diag.iter().all(|d| d.ends_with(":err"))
        && let Some(e) = network_err
    {
        return Err(format!("VK недоступен: {e}"));
    }
    Err(format!(
        "Сессия VK не подтверждена (c={count}, nsid={}; {})",
        u8::from(has_nsid),
        diag.join("; ")
    ))
}

fn find_first_i64(hay: &str, markers: &[&str]) -> Option<i64> {
    for m in markers {
        let mut rest = hay;
        while let Some(pos) = rest.find(m) {
            let after = &rest[pos + m.len()..];
            let digits: String = after
                .chars()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if digits.len() >= 4
                && let Ok(v) = digits.parse::<i64>()
                && v > 0
            {
                return Some(v);
            }
            rest = after;
        }
    }
    None
}

fn find_between<'a>(hay: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let s = hay.find(start)? + start.len();
    let e = hay[s..].find(end)? + s;
    Some(&hay[s..e])
}

fn parse_al_json(raw: &str) -> Result<Value, String> {
    let clean = raw
        .trim_start()
        .strip_prefix("<!--")
        .unwrap_or(raw.trim_start());
    serde_json::from_str::<Value>(clean)
        .map_err(|e| format!("VK вернул неожиданный формат (сессия истекла?): {e}"))
}

fn parse_audio_tuple(item: &Value) -> Option<VkTrack> {
    let arr = item.as_array()?;
    let id = arr.first()?.as_i64()?;
    let owner_id = arr.get(1)?.as_i64()?;
    let url = arr
        .get(2)
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    let title = decode_html_entities(arr.get(3)?.as_str()?.trim());
    let artist = decode_html_entities(arr.get(4)?.as_str()?.trim());
    let duration_sec = arr.get(5).and_then(|v| v.as_u64()).unwrap_or(0);
    let hashes = arr.get(13).and_then(|v| v.as_str()).unwrap_or("");
    let hash_parts: Vec<&str> = hashes.split('/').collect();
    let action_hash = hash_parts.get(2).copied().unwrap_or("").to_string();
    let url_hash = hash_parts.get(5).copied().unwrap_or("").to_string();
    if title.is_empty() {
        return None;
    }
    Some(VkTrack {
        id,
        owner_id,
        artist,
        title,
        duration_sec,
        url,
        action_hash,
        url_hash,
    })
}

fn fetch_al_section(
    cookie: &str,
    ua: &str,
    owner_id: i64,
    playlist_id: i64,
    access_hash: &str,
    max_items: usize,
) -> Result<Vec<VkTrack>, String> {
    let ag = agent();
    let mut tracks = Vec::new();
    let mut offset = 0usize;

    loop {
        let form = format!(
            "al=1&act=load_section&owner_id={owner_id}&playlist_id={playlist_id}&access_hash={access_hash}&type=playlist&offset={offset}&claim=0&is_loading_all=1"
        );
        let resp = ag
            .post("https://vk.ru/al_audio.php?act=load_section")
            .header("User-Agent", ua)
            .header("Cookie", cookie)
            .header("X-Requested-With", "XMLHttpRequest")
            .header("Content-Type", "application/x-www-form-urlencoded")
            .header("Origin", "https://vk.ru")
            .header("Referer", &format!("https://vk.ru/audios{owner_id}"))
            .send(form.as_str())
            .map_err(|e| format!("Ошибка запроса к VK: {e}"))?;

        let status = resp.status().as_u16();
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let bytes = resp
            .into_body()
            .read_to_vec()
            .map_err(|e| format!("Ошибка чтения списка VK: {e}"))?;
        if status >= 400 {
            return Err(format!("al_audio HTTP {status}"));
        }
        let text = decode_vk_body(&bytes, &ct);
        let json = parse_al_json(&text)?;

        let data = json
            .get("payload")
            .and_then(|p| p.get(1))
            .and_then(|p| p.get(0));
        let Some(data) = data else {
            break;
        };

        let Some(list) = data.get("list").and_then(|v| v.as_array()) else {
            break;
        };
        if list.is_empty() {
            break;
        }
        for item in list {
            if let Some(vt) = parse_audio_tuple(item) {
                tracks.push(vt);
            }
        }
        if tracks.len() >= max_items {
            break;
        }
        let has_more = data
            .get("hasMore")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            != 0;
        let next_off = data
            .get("nextOffset")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize)
            .unwrap_or(offset + list.len());
        if !has_more || next_off <= offset {
            break;
        }
        offset = next_off;
        std::thread::sleep(Duration::from_millis(200));
    }

    Ok(tracks)
}

fn parse_data_audio_attrs(html: &str) -> Vec<VkTrack> {
    let mut out = Vec::new();
    for (needle, quote) in [("data-audio=\"", '"'), ("data-audio='", '\'')] {
        let mut rest = html;
        while let Some(pos) = rest.find(needle) {
            let after = &rest[pos + needle.len()..];
            let Some(end) = after.find(quote) else {
                break;
            };
            let raw_attr = decode_html_entities(&after[..end]);
            if let Ok(val) = serde_json::from_str::<Value>(&raw_attr)
                && let Some(vt) = parse_audio_tuple(&val)
            {
                out.push(vt);
            }
            rest = &after[end + 1..];
        }
    }
    out
}

/// Fallback parser for `m.vk.ru/audios{uid}` and `m.vk.ru/audio` (UTF-8 mobile HTML).
fn fetch_mobile_html_tracks(cookie: &str, ua: &str, uid: i64) -> Result<Vec<VkTrack>, String> {
    let ag = agent();
    let urls = [
        format!("https://m.vk.ru/audios{uid}"),
        "https://m.vk.ru/audio".to_string(),
    ];
    let mut last_err = None;
    for url in urls {
        let resp = match ag
            .get(&url)
            .header("User-Agent", ua)
            .header("Cookie", cookie)
            .header("Accept-Language", "ru-RU,ru;q=0.9")
            .call()
        {
            Ok(r) => r,
            Err(e) => {
                last_err = Some(format!("Ошибка m.vk.ru: {e}"));
                continue;
            }
        };
        let status = resp.status().as_u16();
        let ct = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        let Ok(bytes) = resp.into_body().read_to_vec() else {
            last_err = Some("Ошибка чтения m.vk.ru".to_string());
            continue;
        };
        if status >= 400 {
            last_err = Some(format!("m.vk.ru HTTP {status}"));
            continue;
        }
        let html = decode_vk_body(&bytes, &ct);
        let parsed = parse_data_audio_attrs(&html);
        if !parsed.is_empty() {
            return Ok(parsed);
        }
    }
    if let Some(e) = last_err {
        return Err(e);
    }
    Ok(Vec::new())
}

fn fetch_playlists_meta(cookie: &str, ua: &str, uid: i64) -> Vec<(i64, i64, String, String)> {
    let ag = agent();
    let url = format!("https://vk.ru/audios{uid}?section=playlists");
    let Ok(resp) = ag
        .get(&url)
        .header("User-Agent", ua)
        .header("Cookie", cookie)
        .call()
    else {
        return Vec::new();
    };
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let Ok(bytes) = resp.into_body().read_to_vec() else {
        return Vec::new();
    };
    let html = decode_vk_body(&bytes, &ct);

    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let needle = "audio_playlist";
    let mut rest = html.as_str();
    while let Some(pos) = rest.find(needle) {
        let after = &rest[pos + needle.len()..];
        let Some(us) = after.find('_') else {
            rest = after;
            continue;
        };
        let owner_s = &after[..us];
        let Ok(owner_id) = owner_s.parse::<i64>() else {
            rest = after;
            continue;
        };
        let id_rest = &after[us + 1..];
        let id_len = id_rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if id_len == 0 {
            rest = after;
            continue;
        }
        let Ok(pid) = id_rest[..id_len].parse::<i64>() else {
            rest = after;
            continue;
        };
        if pid <= 0 || !seen.insert((owner_id, pid)) {
            rest = &id_rest[id_len..];
            continue;
        }
        let chunk = &id_rest[id_len..id_rest.len().min(id_len + 600)];
        let access_hash = find_between(chunk, "access_hash=", "&")
            .or_else(|| find_between(chunk, "access_hash=", "\""))
            .or_else(|| find_between(chunk, "/", "\""))
            .filter(|h| h.len() >= 10 && h.chars().all(|c| c.is_ascii_hexdigit()))
            .unwrap_or("")
            .to_string();
        let title = find_between(chunk, "audio_item__title", "</a>")
            .and_then(|s| s.split('>').nth(1))
            .map(|s| decode_html_entities(s.trim()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Плейлист {pid}"));
        out.push((owner_id, pid, access_hash, title));
        if out.len() >= 20 {
            break;
        }
        rest = &id_rest[id_len..];
    }
    out
}

const FALLBACK_UAS: &[&str] = &[
    VK_UA,
    "Mozilla/5.0 (X11; Linux x86_64; rv:136.0) Gecko/20100101 Firefox/136.0",
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
];

/// Validates `remixsid` cookie and fetches user's saved music & playlists (no Kate Mobile API quota!).
pub fn sync_account(cookie: &str, user_agent: &str) -> Result<VkCache, String> {
    let trimmed_ua = user_agent.trim();
    let (ua, uid, user_name) = if !trimmed_ua.is_empty() {
        let (uid, name) = fetch_user_profile(cookie, trimmed_ua)?;
        (trimmed_ua, uid, name)
    } else {
        let mut last_err = String::new();
        let mut found = None;
        for &cand in FALLBACK_UAS {
            match fetch_user_profile(cookie, cand) {
                Ok((uid, name)) => {
                    found = Some((cand, uid, name));
                    break;
                }
                Err(e) => last_err = e,
            }
        }
        found.ok_or(last_err)?
    };

    let mut tracks = fetch_al_section(cookie, ua, uid, -1, "", 1000).unwrap_or_default();
    if tracks.is_empty() {
        tracks = fetch_mobile_html_tracks(cookie, ua, uid).unwrap_or_default();
    }

    let mut playlists = Vec::new();
    for (owner_id, pid, hash, title) in fetch_playlists_meta(cookie, ua, uid) {
        std::thread::sleep(Duration::from_millis(200));
        if let Ok(pl_tracks) = fetch_al_section(cookie, ua, owner_id, pid, &hash, 400)
            && !pl_tracks.is_empty()
        {
            let count = pl_tracks.len();
            playlists.push(VkPlaylist {
                id: pid,
                owner_id,
                access_key: hash,
                title,
                count,
                tracks: pl_tracks,
            });
        }
    }

    if tracks.is_empty() && playlists.is_empty() {
        return Err(format!(
            "Вход выполнен (id{uid}), но треки не найдены — открой раздел музыки в VK или повтори вход"
        ));
    }

    let cache = VkCache {
        user_id: uid,
        user_name,
        user_agent: ua.to_string(),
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
        if vk.duration_sec >= 60 && cand.duration_sec <= 35 {
            return -10.0;
        }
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

/// Resolves a metadata-only track via SoundCloud and/or Hitmo,
/// downloads & caches it locally, and returns a playable `Track`.
pub fn resolve_meta_track(
    artist: &str,
    title: &str,
    duration_sec: u64,
    source: OnlineSource,
) -> Result<Track, String> {
    let stub = VkTrack {
        id: 0,
        owner_id: 0,
        artist: artist.to_string(),
        title: title.to_string(),
        duration_sec,
        url: String::new(),
        action_hash: String::new(),
        url_hash: String::new(),
    };
    let query = format!("{} {}", stub.artist, stub.title).trim().to_string();
    let mut best: Option<(f32, ScTrack)> = None;

    let try_sc = |best: &mut Option<(f32, ScTrack)>| {
        if let Ok(list) = soundcloud::search_tracks(&query)
            && let Some(m) = pick_best_match(&stub, list)
            && best.as_ref().map(|(b, _)| m.0 > *b).unwrap_or(true)
        {
            *best = Some(m);
        }
    };
    let try_hitmo = |best: &mut Option<(f32, ScTrack)>| {
        if let Ok(list) = crate::hitmo::search(&query, 15)
            && let Some(m) = pick_best_match(&stub, list)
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
            if best.as_ref().map(|(s, _)| *s < 3.4).unwrap_or(true) {
                try_hitmo(&mut best);
            }
        }
    }

    let Some((_, chosen)) = best else {
        return Err(format!(
            "Не найден на SC/Hitmo: {} — {}",
            stub.artist, stub.title
        ));
    };

    let mut track = soundcloud::download_and_cache(&chosen)?;
    if !stub.title.is_empty() {
        track.title = stub.title;
    }
    if !stub.artist.is_empty() {
        track.artist = stub.artist;
    }
    if track.duration_sec == 0 && stub.duration_sec > 0 {
        track.duration_sec = stub.duration_sec;
    }
    Ok(track)
}

const VK_ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMN0PQRSTUVWXYZO123456789+/=";

fn vk_b64_decode(input: &str) -> String {
    let mut temp = 0u32;
    let mut bit_idx = 0usize;
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    for b in input.bytes() {
        let Some(pos) = VK_ALPHA.iter().position(|&c| c == b) else {
            continue;
        };
        temp = if bit_idx % 4 != 0 {
            temp.wrapping_mul(64).wrapping_add(pos as u32)
        } else {
            pos as u32
        };
        let old = bit_idx;
        bit_idx += 1;
        if old % 4 != 0 {
            let shift = (-(2 * bit_idx as i32) & 6) as u32;
            let val = (0xFF & (temp >> shift)) as u8;
            if val != 0 {
                out.push(val);
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn vk_shuffle_indices(len: usize, mut seed: i64) -> Vec<usize> {
    let mut res = vec![0usize; len];
    if len == 0 {
        return res;
    }
    let l = len as i64;
    for i in (0..len).rev() {
        let ii = i as i64;
        seed = (l.wrapping_mul(ii + 1) ^ seed.wrapping_add(ii)).rem_euclid(l);
        res[i] = seed as usize;
    }
    res
}

fn apply_vk_shuffle(cur: &mut [u8], seed: i64) {
    let idxs = vk_shuffle_indices(cur.len(), seed);
    for o in 1..cur.len() {
        let j = idxs[cur.len() - 1 - o];
        if j < cur.len() {
            cur.swap(o, j);
        }
    }
}

fn decode_vk_url(raw: &str, user_id: i64) -> Option<String> {
    if raw.starts_with("http://") || raw.starts_with("https://") {
        if !raw.contains("audio_api_unavailable") {
            return Some(raw.to_string());
        }
    }
    let extra = raw.split("?extra=").nth(1)?;
    let (part1, part2) = extra.split_once('#')?;
    let mut cur: Vec<u8> = vk_b64_decode(part1).into_bytes();
    let ops_str = vk_b64_decode(part2);
    for op_raw in ops_str.split('\x09').rev() {
        if op_raw.is_empty() {
            continue;
        }
        let mut chars = op_raw.chars();
        let op = chars.next()?;
        let arg = chars.as_str();
        match op {
            'v' => cur.reverse(),
            'r' => {
                let shift = arg.parse::<usize>().unwrap_or(0);
                let mut doubled = Vec::with_capacity(VK_ALPHA.len() * 2);
                doubled.extend_from_slice(VK_ALPHA);
                doubled.extend_from_slice(VK_ALPHA);
                for b in cur.iter_mut() {
                    if let Some(idx) = doubled.iter().rposition(|&c| c == *b)
                        && idx >= shift
                    {
                        *b = doubled[idx - shift];
                    }
                }
            }
            's' => {
                let seed = arg.parse::<i64>().unwrap_or(0);
                apply_vk_shuffle(&mut cur, seed);
            }
            'i' => {
                let seed = arg.parse::<i64>().unwrap_or(0) ^ user_id;
                apply_vk_shuffle(&mut cur, seed);
            }
            'x' => {
                if let Some(key) = arg.bytes().next() {
                    for b in cur.iter_mut() {
                        *b ^= key;
                    }
                }
            }
            _ => {}
        }
    }
    let decoded = String::from_utf8(cur).ok()?;
    if decoded.starts_with("http://") || decoded.starts_with("https://") {
        Some(decoded)
    } else {
        None
    }
}

/// Converts a VK HLS playlist URL (`.../hash/index.m3u8`) into a direct MP3 URL (`.../hash.mp3`).
fn m3u8_to_mp3_url(url: &str) -> Option<String> {
    let base = url.split('?').next()?;
    let trimmed = base.strip_suffix("/index.m3u8")?;
    let (prefix, last) = trimmed.rsplit_once('/')?;
    if prefix.is_empty() || last.is_empty() {
        return None;
    }
    Some(format!("{prefix}/{last}.mp3"))
}

fn fetch_vk_audio_url(vk: &VkTrack, cookie: &str, ua: &str, uid: i64) -> Result<String, String> {
    if !vk.url.is_empty()
        && let Some(decoded) = decode_vk_url(&vk.url, uid)
    {
        return Ok(decoded);
    }

    let id_param = if !vk.action_hash.is_empty() || !vk.url_hash.is_empty() {
        format!(
            "{}_{}_{}_{}",
            vk.owner_id, vk.id, vk.action_hash, vk.url_hash
        )
    } else {
        format!("{}_{}", vk.owner_id, vk.id)
    };
    let form = format!("al=1&act=reload_audio&ids={id_param}");
    let ag = agent();
    let resp = ag
        .post("https://vk.ru/al_audio.php?act=reload_audio")
        .header("User-Agent", ua)
        .header("Cookie", cookie)
        .header("X-Requested-With", "XMLHttpRequest")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .header("Origin", "https://vk.ru")
        .header("Referer", &format!("https://vk.ru/audios{uid}"))
        .send(form.as_str())
        .map_err(|e| format!("Ошибка reload_audio VK: {e}"))?;
    if resp.status().as_u16() >= 400 {
        return Err(format!("reload_audio HTTP {}", resp.status().as_u16()));
    }
    let ct = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = resp
        .into_body()
        .read_to_vec()
        .map_err(|e| format!("Ошибка чтения reload_audio: {e}"))?;
    let text = decode_vk_body(&bytes, &ct);
    let json = parse_al_json(&text)?;
    let raw_url = json
        .get("payload")
        .and_then(|p| p.get(1))
        .and_then(|p| p.get(0))
        .and_then(|p| p.get(0))
        .and_then(|p| p.get(2))
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if raw_url.is_empty() {
        return Err("VK не вернул URL трека".to_string());
    }
    decode_vk_url(raw_url, uid).ok_or_else(|| "Не удалось декодировать URL VK".to_string())
}

pub fn cached_track_path(vk: &VkTrack) -> Option<PathBuf> {
    let p = crate::library::music_dir().join(format!("vk_{}_{}.mp3", vk.owner_id, vk.id));
    if p.exists() && fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 16_384 {
        Some(p)
    } else {
        None
    }
}

fn download_direct_url(url: &str, dest: &std::path::Path, ua: &str) -> Result<(), String> {
    let ag = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(90)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut resp = ag
        .get(url)
        .header("User-Agent", ua)
        .header("Referer", "https://vk.ru/")
        .call()
        .map_err(|e| format!("Ошибка загрузки VK: {e}"))?;
    if resp.status().as_u16() >= 400 {
        return Err(format!("VK CDN HTTP {}", resp.status().as_u16()));
    }
    let tmp = dest.with_extension("part");
    {
        let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
        if let Err(e) = std::io::copy(&mut resp.body_mut().as_reader(), &mut f) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Ошибка записи MP3 VK: {e}"));
        }
    }
    let size = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    if size < 16_384 {
        let _ = fs::remove_file(&tmp);
        return Err("VK вернул пустой файл".to_string());
    }
    fs::rename(&tmp, dest).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

fn download_direct(vk: &VkTrack, cookie: &str, ua: &str, uid: i64) -> Result<Track, String> {
    let dir = crate::library::music_dir();
    let _ = fs::create_dir_all(&dir);
    let dest = dir.join(format!("vk_{}_{}.mp3", vk.owner_id, vk.id));

    if cached_track_path(vk).is_none() {
        let url = fetch_vk_audio_url(vk, cookie, ua, uid)?;
        if url.contains(".m3u8") {
            let mp3_try = m3u8_to_mp3_url(&url);
            let direct_ok = mp3_try
                .as_deref()
                .is_some_and(|m| download_direct_url(m, &dest, ua).is_ok());
            if !direct_ok {
                let ag = agent();
                let m3u8 = ag
                    .get(&url)
                    .header("User-Agent", ua)
                    .header("Referer", "https://vk.ru/")
                    .call()
                    .map_err(|e| format!("Ошибка HLS VK: {e}"))?
                    .into_body()
                    .read_to_string()
                    .map_err(|e| format!("Ошибка чтения HLS VK: {e}"))?;
                if m3u8.contains("METHOD=AES-128") {
                    return Err("VK HLS зашифрован (AES-128)".to_string());
                }
                let base = url.rsplit_once('/').map(|(b, _)| b).unwrap_or("");
                let mut segs = Vec::new();
                for line in m3u8.lines() {
                    let t = line.trim();
                    if t.is_empty() || t.starts_with('#') {
                        continue;
                    }
                    let full = if t.starts_with("http://") || t.starts_with("https://") {
                        t.to_string()
                    } else {
                        format!("{base}/{t}")
                    };
                    segs.push(full);
                }
                if segs.is_empty() {
                    return Err("Пустой HLS-плейлист VK".to_string());
                }
                let tmp = dest.with_extension("part");
                let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
                for seg_url in segs {
                    let mut r = ag
                        .get(&seg_url)
                        .header("User-Agent", ua)
                        .call()
                        .map_err(|e| format!("Ошибка сегмента VK: {e}"))?;
                    if let Err(e) = std::io::copy(&mut r.body_mut().as_reader(), &mut f) {
                        let _ = fs::remove_file(&tmp);
                        return Err(e.to_string());
                    }
                }
                drop(f);
                let size = fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
                if size < 16_384 {
                    let _ = fs::remove_file(&tmp);
                    return Err("VK HLS файл слишком маленький".to_string());
                }
                fs::rename(&tmp, &dest).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    e.to_string()
                })?;
            }
        } else {
            download_direct_url(&url, &dest, ua)?;
        }
    }

    Ok(Track {
        path: dest,
        title: vk.title.clone(),
        artist: vk.artist.clone(),
        album: "VK Музыка".to_string(),
        duration_sec: vk.duration_sec,
        format: "MP3".to_string(),
        bitrate_kbps: None,
        sample_rate: None,
    })
}

/// Downloads audio directly from VK Music via `remixsid`; falls back to SC/Hitmo if unavailable/encrypted.
pub fn resolve_and_download(
    vk: &VkTrack,
    cookie: &str,
    user_agent: &str,
    uid: i64,
    source: OnlineSource,
) -> Result<Track, String> {
    let ua = if user_agent.trim().is_empty() {
        VK_UA
    } else {
        user_agent.trim()
    };
    if !cookie.trim().is_empty() && uid > 0 {
        match download_direct(vk, cookie.trim(), ua, uid) {
            Ok(track) => return Ok(track),
            Err(err) => {
                eprintln!("AIzbik VK direct fallback ({}_{}): {err}", vk.owner_id, vk.id);
            }
        }
    }
    resolve_meta_track(&vk.artist, &vk.title, vk.duration_sec, source)
}
