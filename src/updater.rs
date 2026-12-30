use serde::Deserialize;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const API_LATEST: &str = "https://api.github.com/repos/Korsany/AIzbik/releases/latest";

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub download_url: String,
    pub asset_name: String,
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

fn is_newer(remote: &str, local: &str) -> bool {
    match (parse_semver(remote), parse_semver(local)) {
        (Some(r), Some(l)) => r > l,
        _ => false,
    }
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
        assets
            .iter()
            .find(|a| a.name == "aizbik-linux-x86_64")
    } else if cfg!(target_os = "android") {
        assets
            .iter()
            .find(|a| a.name == "aizbik-android-arm64.apk" || a.name.ends_with(".apk"))
    } else {
        None
    }
}

pub fn check_for_update() -> Result<Option<UpdateInfo>, String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build()
        .new_agent();

    let ua = format!("AIzbik/{CURRENT_VERSION}");
    let resp = agent
        .get(API_LATEST)
        .header("User-Agent", &ua)
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Не удалось проверить обновления: {e}"))?;

    let rel: GhRelease = resp
        .into_body()
        .read_json()
        .map_err(|e| format!("Ошибка ответа GitHub: {e}"))?;

    if !is_newer(&rel.tag_name, CURRENT_VERSION) {
        return Ok(None);
    }

    let asset = pick_asset(&rel.assets)
        .ok_or_else(|| "В релизе не найден файл для этой системы".to_string())?;

    let version = rel.tag_name.trim_start_matches(['v', 'V']).to_string();
    Ok(Some(UpdateInfo {
        version,
        notes: rel.body,
        download_url: asset.browser_download_url.clone(),
        asset_name: asset.name.clone(),
        html_url: rel.html_url,
    }))
}

pub fn download_and_install(info: &UpdateInfo) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к программе: {e}"))?;

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .build()
        .new_agent();
    let ua = format!("AIzbik/{CURRENT_VERSION}");

    let mut resp = agent
        .get(&info.download_url)
        .header("User-Agent", &ua)
        .call()
        .map_err(|e| format!("Ошибка загрузки: {e}"))?;

    let tmp_path = std::env::temp_dir().join(format!("aizbik-update-{}", info.asset_name));
    {
        let mut out = fs::File::create(&tmp_path)
            .map_err(|e| format!("Не удалось создать временный файл: {e}"))?;
        let mut reader = resp.body_mut().as_reader();
        io::copy(&mut reader, &mut out)
            .map_err(|e| format!("Ошибка записи обновления: {e}"))?;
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
                .spawn()
                .map_err(|e| format!("Не удалось запустить MSI-установщик: {e}"))?;
            return Ok(());
        }
        let is_setup = lower.contains("setup");
        if is_setup {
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
