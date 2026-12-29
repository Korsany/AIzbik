#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod hitmo;
mod library;
mod lyrics;
mod media_keys;
mod model;
mod soundcloud;
mod theme;
mod ui;
mod updater;

use egui::{FontData, FontDefinitions, FontFamily, IconData, ViewportBuilder};
use std::sync::Arc;

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const LUCIDE_TTF: &[u8] = include_bytes!("../assets/lucide.ttf");

fn load_window_icon() -> Option<Arc<IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn try_load_font(paths: &[&str]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            return Some(bytes);
        }
    }
    None
}

fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    let (reg_paths, med_paths, bold_paths, mono_paths): (&[&str], &[&str], &[&str], &[&str]) =
        if cfg!(target_os = "windows") {
            (
                &[r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf"],
                &[r"C:\Windows\Fonts\seguisb.ttf", r"C:\Windows\Fonts\segoeui.ttf"],
                &[r"C:\Windows\Fonts\segoeuib.ttf", r"C:\Windows\Fonts\arialbd.ttf"],
                &[r"C:\Windows\Fonts\consola.ttf", r"C:\Windows\Fonts\lucon.ttf"],
            )
        } else {
            (
                &[
                    "/home/korsany/.fonts/Geist/ttf/Geist-Regular.ttf",
                    "/home/korsany/.fonts/Roboto/Roboto-Regular.ttf",
                    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                    "/usr/share/fonts/TTF/DejaVuSans.ttf",
                ],
                &[
                    "/home/korsany/.fonts/Geist/ttf/Geist-Medium.ttf",
                    "/home/korsany/.fonts/Roboto-Medium.ttf",
                    "/home/korsany/.fonts/Geist/ttf/Geist-Regular.ttf",
                    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                ],
                &[
                    "/home/korsany/.fonts/Geist/ttf/Geist-SemiBold.ttf",
                    "/home/korsany/.fonts/Geist/ttf/Geist-Bold.ttf",
                    "/home/korsany/.fonts/Roboto/Roboto-Bold.ttf",
                    "/usr/share/fonts/noto/NotoSans-Bold.ttf",
                ],
                &[
                    "/home/korsany/.fonts/GeistMono/ttf/GeistMono-Medium.ttf",
                    "/home/korsany/.fonts/GeistMono/ttf/GeistMono-Regular.ttf",
                    "/usr/share/fonts/TTF/JetBrainsMonoNL-Medium.ttf",
                ],
            )
        };

    // Fallback to user's home dir dynamically when possible on Linux
    let home = std::env::var("HOME").ok();
    let resolve_user_font = |list: &[&str]| -> Option<Vec<u8>> {
        if let Some(bytes) = try_load_font(list) {
            return Some(bytes);
        }
        if let Some(h) = &home {
            for p in list {
                if let Some(rest) = p.strip_prefix("/home/korsany/") {
                    let alt = format!("{h}/{rest}");
                    if let Ok(bytes) = std::fs::read(&alt) {
                        return Some(bytes);
                    }
                }
            }
        }
        None
    };

    if let Some(bytes) = resolve_user_font(reg_paths) {
        fonts
            .font_data
            .insert("ui_reg".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "ui_reg".to_owned());
        }
    }

    let med_key = if let Some(bytes) = resolve_user_font(med_paths) {
        fonts
            .font_data
            .insert("ui_med".to_owned(), Arc::new(FontData::from_owned(bytes)));
        "ui_med"
    } else {
        "ui_reg"
    };
    let mut med_stack = vec![med_key.to_owned()];
    if med_key != "ui_reg" && fonts.font_data.contains_key("ui_reg") {
        med_stack.push("ui_reg".to_owned());
    }
    med_stack.push("Ubuntu-Light".to_owned());
    fonts
        .families
        .insert(FontFamily::Name("medium".into()), med_stack);

    let bold_key = if let Some(bytes) = resolve_user_font(bold_paths) {
        fonts
            .font_data
            .insert("ui_bold".to_owned(), Arc::new(FontData::from_owned(bytes)));
        "ui_bold"
    } else {
        med_key
    };
    let mut bold_stack = vec![bold_key.to_owned()];
    if bold_key != "ui_reg" && fonts.font_data.contains_key("ui_reg") {
        bold_stack.push("ui_reg".to_owned());
    }
    bold_stack.push("Ubuntu-Light".to_owned());
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_stack);

    if let Some(bytes) = resolve_user_font(mono_paths) {
        fonts
            .font_data
            .insert("ui_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
            fam.insert(0, "ui_mono".to_owned());
        }
    }

    fonts.font_data.insert(
        "lucide".to_owned(),
        Arc::new(FontData::from_static(LUCIDE_TTF)),
    );
    fonts
        .families
        .insert(FontFamily::Name("lucide".into()), vec!["lucide".to_owned()]);

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    updater::cleanup_old_exe();
    let mut viewport = ViewportBuilder::default()
        .with_title("AIzbik")
        .with_app_id("aizbik")
        .with_inner_size([440.0, 700.0])
        .with_min_inner_size([360.0, 560.0])
        .with_drag_and_drop(true);

    if let Some(icon) = load_window_icon() {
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
            configure_fonts(&cc.egui_ctx);
            Ok(Box::new(ui::AIzbikApp::new(cc)))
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
