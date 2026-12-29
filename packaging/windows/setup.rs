#![windows_subsystem = "windows"]

use std::env;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const APP_VERSION: &str = "1.1.0";
const APP_EXE_GZ: &[u8] = include_bytes!("../../target/x86_64-pc-windows-gnu/release/aizbik.exe.gz");
const APP_ICO: &[u8] = include_bytes!("../../assets/icon.ico");
const CREATE_NO_WINDOW: u32 = 0x08000000;

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, utype: u32) -> i32;
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn msg_box(title: &str, text: &str, flags: u32) -> i32 {
    let t = to_wide(text);
    let c = to_wide(title);
    unsafe { MessageBoxW(0, t.as_ptr(), c.as_ptr(), flags) }
}

fn run_hidden(program: &str, args: &[&str]) {
    let _ = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}

fn install_dir() -> PathBuf {
    let base = env::var("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Users\Public"));
    base.join("Programs").join("AIzbik")
}

fn run_uninstall(silent: bool) {
    if !silent {
        // MB_YESNO | MB_ICONQUESTION = 0x24; IDYES = 6
        if msg_box("Удаление AIzbik", "Удалить AIzbik с этого компьютера?", 0x24) != 6 {
            return;
        }
    }
    run_hidden("taskkill", &["/F", "/IM", "aizbik.exe"]);

    let dir = install_dir();
    let _ = fs::remove_file(dir.join("aizbik.exe"));
    let _ = fs::remove_file(dir.join("aizbik.exe.old"));
    let _ = fs::remove_file(dir.join("icon.ico"));

    // Remove Start Menu & Desktop shortcuts + Uninstall registry key via PowerShell
    let ps = r#"
$sm = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\AIzbik'
if (Test-Path $sm) { Remove-Item -Recurse -Force $sm }
$desk = Join-Path $env:USERPROFILE 'Desktop\AIzbik.lnk'
if (Test-Path $desk) { Remove-Item -Force $desk }
Remove-Item -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik' -Force -ErrorAction SilentlyContinue
"#;
    run_hidden("powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", ps]);

    if !silent {
        msg_box("AIzbik", "AIzbik успешно удалён.", 0x40);
    }

    // Schedule self-deletion of Uninstall.exe & folder after exit
    let dir_s = dir.to_string_lossy().to_string();
    let _ = Command::new("cmd")
        .args(["/C", &format!("ping 127.0.0.1 -n 2 > nul & rmdir /S /Q \"{dir_s}\"")])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn run_install(silent: bool) {
    let dir = install_dir();
    if !silent {
        let prompt = format!(
            "Установить AIzbik v{APP_VERSION}?\n\nПапка установки:\n{}\n\nБудут созданы ярлыки в меню Пуск и на Рабочем столе.",
            dir.display()
        );
        // MB_OKCANCEL | MB_ICONINFORMATION = 0x41; IDOK = 1
        if msg_box("Установка AIzbik", &prompt, 0x41) != 1 {
            return;
        }
    }

    run_hidden("taskkill", &["/F", "/IM", "aizbik.exe"]);

    if let Err(e) = fs::create_dir_all(&dir) {
        if !silent {
            msg_box("Ошибка установки", &format!("Не удалось создать папку:\n{e}"), 0x10);
        }
        return;
    }

    let exe_path = dir.join("aizbik.exe");
    let gz_path = dir.join("aizbik.exe.gz");
    let ico_path = dir.join("icon.ico");
    let uninst_path = dir.join("Uninstall.exe");

    if let Err(e) = fs::write(&gz_path, APP_EXE_GZ) {
        if !silent {
            msg_box("Ошибка установки", &format!("Не удалось записать архив:\n{e}"), 0x10);
        }
        return;
    }
    let gz_s = gz_path.to_string_lossy().replace('\'', "''");
    let exe_s_raw = exe_path.to_string_lossy().replace('\'', "''");
    let gunzip_ps = format!(
        "$in=[IO.File]::OpenRead('{gz_s}');$gz=New-Object IO.Compression.GZipStream($in,[IO.Compression.CompressionMode]::Decompress);$out=[IO.File]::Create('{exe_s_raw}');$gz.CopyTo($out);$out.Dispose();$gz.Dispose();$in.Dispose()"
    );
    run_hidden("powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &gunzip_ps]);
    let _ = fs::remove_file(&gz_path);

    if !exe_path.exists() {
        if !silent {
            msg_box("Ошибка установки", "Не удалось распаковать aizbik.exe.", 0x10);
        }
        return;
    }
    let _ = fs::write(&ico_path, APP_ICO);
    if let Ok(self_exe) = env::current_exe() {
        let _ = fs::copy(self_exe, &uninst_path);
    }

    // Create Start Menu & Desktop shortcuts and Add/Remove Programs entry (HKCU, no admin required)
    let dir_s = dir.to_string_lossy().replace('\'', "''");
    let exe_s = exe_path.to_string_lossy().replace('\'', "''");
    let ico_s = ico_path.to_string_lossy().replace('\'', "''");
    let uni_s = uninst_path.to_string_lossy().replace('\'', "''");

    let ps = format!(
        r#"
$ws = New-Object -ComObject WScript.Shell
$sm = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\AIzbik'
New-Item -ItemType Directory -Force -Path $sm | Out-Null

$s1 = $ws.CreateShortcut((Join-Path $sm 'AIzbik.lnk'))
$s1.TargetPath = '{exe_s}'
$s1.WorkingDirectory = '{dir_s}'
$s1.IconLocation = '{ico_s}'
$s1.Save()

$s2 = $ws.CreateShortcut((Join-Path $sm 'Удалить AIzbik.lnk'))
$s2.TargetPath = '{uni_s}'
$s2.Arguments = '--uninstall'
$s2.IconLocation = '{ico_s}'
$s2.Save()

$desk = Join-Path $env:USERPROFILE 'Desktop\AIzbik.lnk'
$s3 = $ws.CreateShortcut($desk)
$s3.TargetPath = '{exe_s}'
$s3.WorkingDirectory = '{dir_s}'
$s3.IconLocation = '{ico_s}'
$s3.Save()

$reg = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\AIzbik'
New-Item -Path $reg -Force | Out-Null
Set-ItemProperty -Path $reg -Name 'DisplayName' -Value 'AIzbik'
Set-ItemProperty -Path $reg -Name 'DisplayVersion' -Value '{APP_VERSION}'
Set-ItemProperty -Path $reg -Name 'Publisher' -Value 'Korsany'
Set-ItemProperty -Path $reg -Name 'InstallLocation' -Value '{dir_s}'
Set-ItemProperty -Path $reg -Name 'DisplayIcon' -Value '{ico_s}'
Set-ItemProperty -Path $reg -Name 'UninstallString' -Value '"{uni_s}" --uninstall'
Set-ItemProperty -Path $reg -Name 'NoModify' -Value 1 -Type DWord
Set-ItemProperty -Path $reg -Name 'NoRepair' -Value 1 -Type DWord
"#
    );
    run_hidden("powershell", &["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &ps]);

    // Launch AIzbik immediately
    let _ = Command::new(&exe_path).current_dir(&dir).spawn();
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a == "--silent");
    let uninstall = args.iter().any(|a| a == "--uninstall" || a.eq_ignore_ascii_case("/U"));

    if uninstall {
        run_uninstall(silent);
    } else {
        run_install(silent);
    }
}
