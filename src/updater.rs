use serde::Deserialize;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "android"))]
use std::process::Command;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const API_LATEST: &str = "https://api.github.com/repos/Korsany/AIzbik/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub is_rebuild: bool,
    pub notes: String,
    pub download_url: String,
    pub asset_name: String,
    pub sha256: Option<String>,
    pub size_bytes: u64,
    pub html_url: String,
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
    #[serde(default)]
    size: u64,
}

fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let base = clean.split('-').next()?;
    let mut parts = base.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

fn extract_sha256(digest: Option<&str>) -> Option<String> {
    let d = digest?.trim();
    let hex = d
        .strip_prefix("sha256:")
        .or_else(|| d.strip_prefix("SHA256:"))
        .unwrap_or(d);
    if hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(hex.to_ascii_lowercase())
    } else {
        None
    }
}

/// Minimal pure-Rust SHA-256 (FIPS 180-4) to avoid extra crate dependencies.
fn sha256_file(path: &Path) -> io::Result<String> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut file = fs::File::open(path)?;
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut buf = [0u8; 64];
    let mut buf_len = 0usize;
    let mut total_bytes: u64 = 0;

    loop {
        let n = file.read(&mut buf[buf_len..])?;
        if n == 0 {
            break;
        }
        buf_len += n;
        total_bytes += n as u64;
        if buf_len == 64 {
            compress(&mut h, &buf);
            buf_len = 0;
        }
    }

    buf[buf_len] = 0x80;
    buf_len += 1;
    if buf_len > 56 {
        buf[buf_len..].fill(0);
        compress(&mut h, &buf);
        buf_len = 0;
    }
    buf[buf_len..56].fill(0);
    let bit_len = total_bytes.wrapping_mul(8);
    buf[56..64].copy_from_slice(&bit_len.to_be_bytes());
    compress(&mut h, &buf);

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    Ok(out)
}

/// Removes leftover `.old` executable left after a Windows/Linux self-update.
pub fn cleanup_old_exe() {
    if let Ok(exe) = std::env::current_exe() {
        let old = PathBuf::from(format!("{}.old", exe.display()));
        if old.exists() {
            let _ = fs::remove_file(&old);
        }
    }
}

fn pick_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    if cfg!(target_os = "windows") {
        // Prefer direct binary replacement (instant, no UAC, works in both installed & portable modes)
        assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("aizbik-windows-x86_64.exe"))
            .or_else(|| assets.iter().find(|a| a.name.to_lowercase().ends_with(".msi")))
            .or_else(|| {
                assets.iter().find(|a| {
                    let n = a.name.to_lowercase();
                    n.contains("setup") && n.ends_with(".exe")
                })
            })
    } else if cfg!(target_os = "linux") {
        assets.iter().find(|a| a.name == "aizbik-linux-x86_64")
    } else if cfg!(target_os = "android") {
        assets
            .iter()
            .find(|a| a.name == "aizbik-android-arm64.apk" || a.name.ends_with(".apk"))
    } else {
        None
    }
}

/// Checks GitHub Releases for a newer version.
/// When `allow_same_version_digest` is true (manual check on desktop), also detects
/// re-uploaded assets for the same version tag by comparing the SHA-256 digest of `current_exe()`.
pub fn check_for_update(allow_same_version_digest: bool) -> Result<Option<UpdateInfo>, String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .http_status_as_error(false)
        .build()
        .new_agent();

    let ua = format!("AIzbik/{CURRENT_VERSION}");
    let resp = agent
        .get(API_LATEST)
        .header("User-Agent", &ua)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Не удалось проверить обновления: {e}"))?;

    let status = resp.status().as_u16();
    if status == 403 || status == 429 {
        return Err("Лимит запросов GitHub — попробуй позже".to_string());
    }
    if status >= 400 {
        return Err(format!("Ошибка GitHub API (HTTP {status})"));
    }

    let rel: GhRelease = resp
        .into_body()
        .read_json()
        .map_err(|e| format!("Ошибка ответа GitHub: {e}"))?;

    let (Some(remote_v), Some(local_v)) = (parse_semver(&rel.tag_name), parse_semver(CURRENT_VERSION))
    else {
        return Ok(None);
    };

    let asset = pick_asset(&rel.assets)
        .ok_or_else(|| "В релизе не найден файл для этой системы".to_string())?;
    let remote_sha = extract_sha256(asset.digest.as_deref());

    let is_rebuild = if remote_v > local_v {
        false
    } else if remote_v == local_v && allow_same_version_digest && !cfg!(target_os = "android") {
        let Some(ref expected) = remote_sha else {
            return Ok(None);
        };
        let is_direct_bin = asset.name.eq_ignore_ascii_case("aizbik-linux-x86_64")
            || asset.name.eq_ignore_ascii_case("aizbik-windows-x86_64.exe");
        if !is_direct_bin {
            return Ok(None);
        }
        let Ok(exe) = std::env::current_exe() else {
            return Ok(None);
        };
        let Ok(local_sha) = sha256_file(&exe) else {
            return Ok(None);
        };
        if &local_sha == expected {
            return Ok(None);
        }
        true
    } else {
        return Ok(None);
    };

    let version = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    Ok(Some(UpdateInfo {
        version,
        is_rebuild,
        notes: rel.body,
        download_url: asset.browser_download_url.clone(),
        asset_name: asset.name.clone(),
        sha256: remote_sha,
        size_bytes: asset.size,
        html_url: rel.html_url,
    }))
}

pub fn download_and_install(info: &UpdateInfo) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к программе: {e}"))?;

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let ua = format!("AIzbik/{CURRENT_VERSION}");

    let mut resp = agent
        .get(&info.download_url)
        .header("User-Agent", &ua)
        .call()
        .map_err(|e| format!("Ошибка загрузки: {e}"))?;

    let status = resp.status().as_u16();
    if status >= 400 {
        return Err(format!("Ошибка загрузки файла (HTTP {status})"));
    }

    let tmp_path = std::env::temp_dir().join(format!("aizbik-update-{}", info.asset_name));
    {
        let mut out = fs::File::create(&tmp_path)
            .map_err(|e| format!("Не удалось создать временный файл: {e}"))?;
        let mut reader = resp.body_mut().as_reader();
        if let Err(e) = io::copy(&mut reader, &mut out) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Ошибка записи обновления: {e}"));
        }
    }

    let meta = fs::metadata(&tmp_path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Не удалось проверить скачанный файл: {e}")
    })?;
    if meta.len() < 1024 {
        let _ = fs::remove_file(&tmp_path);
        return Err("Скачанный файл пуст или повреждён".to_string());
    }
    if info.size_bytes > 0 && meta.len() != info.size_bytes {
        let _ = fs::remove_file(&tmp_path);
        return Err("Размер скачанного файла не совпал — попробуй ещё раз".to_string());
    }
    if let Some(ref expected) = info.sha256 {
        let actual = sha256_file(&tmp_path).map_err(|e| {
            let _ = fs::remove_file(&tmp_path);
            format!("Ошибка проверки SHA-256: {e}")
        })?;
        if &actual != expected {
            let _ = fs::remove_file(&tmp_path);
            return Err("Контрольная сумма SHA-256 не совпала — обновление отменено".to_string());
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("chmod failed: {e}"))?;

        let staged = exe.with_file_name(".aizbik-update.tmp");
        let direct_ok = fs::copy(&tmp_path, &staged)
            .and_then(|_| fs::set_permissions(&staged, fs::Permissions::from_mode(0o755)))
            .and_then(|_| fs::rename(&staged, &exe))
            .is_ok();

        if !direct_ok {
            let _ = fs::remove_file(&staged);
            // System-wide install (/usr/bin/aizbik): elevate via pkexec
            let status = Command::new("pkexec")
                .arg("install")
                .arg("-m")
                .arg("755")
                .arg(&tmp_path)
                .arg(&exe)
                .status()
                .map_err(|_| {
                    format!(
                        "Нет прав на перезапись {}. Обнови вручную: {}",
                        exe.display(),
                        info.html_url
                    )
                })?;
            if !status.success() {
                let _ = fs::remove_file(&tmp_path);
                return Err("Обновление отменено".to_string());
            }
        }
        let _ = fs::remove_file(&tmp_path);
        Command::new(&exe)
            .spawn()
            .map_err(|e| format!("Обновлено, но не удалось перезапустить: {e}"))?;
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        let lower = info.asset_name.to_lowercase();
        if lower.ends_with(".msi") {
            Command::new("msiexec")
                .arg("/i")
                .arg(&tmp_path)
                .arg("/passive")
                .arg("/norestart")
                .spawn()
                .map_err(|e| format!("Не удалось запустить MSI-установщик: {e}"))?;
            return Ok(());
        }
        if lower.contains("setup") {
            Command::new(&tmp_path)
                .arg("/S")
                .spawn()
                .map_err(|e| format!("Не удалось запустить установщик: {e}"))?;
            return Ok(());
        }

        let old_path = PathBuf::from(format!("{}.old", exe.display()));
        let _ = fs::remove_file(&old_path);
        fs::rename(&exe, &old_path)
            .map_err(|e| format!("Не удалось подготовить замену файла: {e}"))?;
        if let Err(e) = fs::copy(&tmp_path, &exe) {
            // Rollback on failure
            let _ = fs::rename(&old_path, &exe);
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("Не удалось записать обновление: {e}"));
        }
        let _ = fs::remove_file(&tmp_path);
        Command::new(&exe)
            .spawn()
            .map_err(|e| format!("Обновлено, но не удалось перезапустить: {e}"))?;
        Ok(())
    }

    #[cfg(target_os = "android")]
    {
        let _ = exe;
        let apk_path = crate::library::data_dir().join("update.apk");
        fs::copy(&tmp_path, &apk_path)
            .map_err(|e| format!("Не удалось сохранить APK: {e}"))?;
        let _ = fs::remove_file(&tmp_path);
        crate::android::install_apk(&apk_path)?;
        Ok(())
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "android")))]
    {
        let _ = fs::remove_file(&tmp_path);
        Err(format!("Автообновление не поддерживается на этой ОС: {}", info.html_url))
    }
}
