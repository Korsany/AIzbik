#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use egui::ViewportBuilder;

fn main() -> eframe::Result<()> {
    aizbik::updater::cleanup_old_exe();
    let mut viewport = ViewportBuilder::default()
        .with_title("AIzbik")
        .with_app_id("aizbik")
        .with_inner_size([440.0, 700.0])
        .with_min_inner_size([360.0, 560.0])
        .with_drag_and_drop(true);

    if let Some(icon) = aizbik::load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        vsync: !cfg!(target_os = "linux"),
        ..Default::default()
    };

    let res = eframe::run_native(
        "AIzbik",
        options,
        Box::new(|cc| {
            aizbik::configure_fonts(&cc.egui_ctx);
            Ok(Box::new(aizbik::ui::AIzbikApp::new(cc)))
        }),
    );

    #[cfg(target_os = "windows")]
    if let Err(ref err) = res {
        show_windows_error(&format!("Не удалось запустить AIzbik:\n\n{err}"));
    }

    res
}

#[cfg(target_os = "windows")]
fn show_windows_error(msg: &str) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(hwnd: isize, text: *const u16, caption: *const u16, utype: u32) -> i32;
    }
    let text: Vec<u16> = msg.encode_utf16().chain(std::iter::once(0)).collect();
    let title: Vec<u16> = "AIzbik — Ошибка запуска"
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10);
    }
}
