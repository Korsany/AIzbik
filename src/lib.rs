#[cfg(target_os = "android")]
pub mod android;
pub mod audio;
pub mod hitmo;
pub mod library;
pub mod lyrics;
pub mod media_keys;
pub mod model;
pub mod soundcloud;
pub mod theme;
pub mod ui;
pub mod updater;
pub mod vk;
pub mod yandex;
pub mod ytm;

use egui::{FontData, FontDefinitions, FontFamily, IconData};
use std::sync::Arc;

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const LUCIDE_TTF: &[u8] = include_bytes!("../assets/lucide.ttf");
#[cfg(target_os = "android")]
const GEIST_REG_TTF: &[u8] = include_bytes!("../assets/geist_reg.ttf");
#[cfg(target_os = "android")]
const GEIST_BOLD_TTF: &[u8] = include_bytes!("../assets/geist_bold.ttf");

pub fn load_window_icon() -> Option<Arc<IconData>> {
    let img = image::load_from_memory(ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();

    #[cfg(target_os = "android")]
    {
        fonts
            .font_data
            .insert("ui_reg".to_owned(), Arc::new(FontData::from_static(GEIST_REG_TTF)));
        fonts
            .font_data
            .insert("ui_bold".to_owned(), Arc::new(FontData::from_static(GEIST_BOLD_TTF)));
        if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
            fam.insert(0, "ui_reg".to_owned());
        }
        fonts.families.insert(
            FontFamily::Name("medium".into()),
            vec!["ui_bold".to_owned(), "ui_reg".to_owned()],
        );
        fonts.families.insert(
            FontFamily::Name("bold".into()),
            vec!["ui_bold".to_owned(), "ui_reg".to_owned()],
        );
        fonts.font_data.insert(
            "lucide".to_owned(),
            Arc::new(FontData::from_static(LUCIDE_TTF)),
        );
        fonts
            .families
            .insert(FontFamily::Name("lucide".into()), vec!["lucide".to_owned()]);
        ctx.set_fonts(fonts);
        return;
    }

    #[cfg(not(target_os = "android"))]
    {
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
                        "~/.fonts/Geist/ttf/Geist-Regular.ttf",
                        "~/.fonts/Roboto/Roboto-Regular.ttf",
                        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                        "/usr/share/fonts/TTF/DejaVuSans.ttf",
                        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                    ],
                    &[
                        "~/.fonts/Geist/ttf/Geist-Medium.ttf",
                        "~/.fonts/Roboto/Roboto-Medium.ttf",
                        "~/.fonts/Geist/ttf/Geist-Regular.ttf",
                        "/usr/share/fonts/noto/NotoSans-Medium.ttf",
                        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
                        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                    ],
                    &[
                        "~/.fonts/Geist/ttf/Geist-SemiBold.ttf",
                        "~/.fonts/Geist/ttf/Geist-Bold.ttf",
                        "~/.fonts/Roboto/Roboto-Bold.ttf",
                        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
                        "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
                        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
                        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
                    ],
                    &[
                        "~/.fonts/GeistMono/ttf/GeistMono-Medium.ttf",
                        "~/.fonts/GeistMono/ttf/GeistMono-Regular.ttf",
                        "/usr/share/fonts/TTF/JetBrainsMonoNL-Medium.ttf",
                        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
                    ],
                )
            };

        let home = dirs::home_dir();
        let resolve_user_font = |list: &[&str]| -> Option<Vec<u8>> {
            for p in list {
                let resolved = if let Some(rest) = p.strip_prefix("~/") {
                    home.as_ref().map(|h| h.join(rest))
                } else {
                    Some(std::path::PathBuf::from(p))
                };
                if let Some(path) = resolved
                    && let Ok(bytes) = std::fs::read(path)
                {
                    return Some(bytes);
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
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: android_activity::AndroidApp) {
    android::init_bridge(&app);
    let options = eframe::NativeOptions {
        android_app: Some(app),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "AIzbik",
        options,
        Box::new(|cc| {
            configure_fonts(&cc.egui_ctx);
            Ok(Box::new(ui::AIzbikApp::new(cc)))
        }),
    );
}
