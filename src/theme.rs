use crate::model::{SkinStyle, YandexTheme};
use egui::Color32;
use image::RgbaImage;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct CoverStats {
    pub avg: Color32,
    pub dom: Color32,
    pub neutral: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct SkinPalette {
    pub bg: Color32,
    pub bg_top: Color32,
    pub bg_bottom: Color32,
    pub surface: Color32,
    pub card: Color32,
    pub stroke: Color32,
    pub text: Color32,
    pub text_2: Color32,
    pub icon: Color32,
    pub icon_dim: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub fill: Color32,
    pub track: Color32,
    pub thumb: Color32,
    pub play_bg: Color32,
    pub play_icon: Color32,
    pub pill: Color32,
    pub pill_on: Color32,
    pub placeholder: Color32,
    pub placeholder_icon: Color32,
    pub dark: bool,
}

impl SkinPalette {
    pub fn lerp(a: &Self, b: &Self, t: f32) -> Self {
        Self {
            bg: mix(a.bg, b.bg, t),
            bg_top: mix(a.bg_top, b.bg_top, t),
            bg_bottom: mix(a.bg_bottom, b.bg_bottom, t),
            surface: mix(a.surface, b.surface, t),
            card: mix(a.card, b.card, t),
            stroke: mix(a.stroke, b.stroke, t),
            text: mix(a.text, b.text, t),
            text_2: mix(a.text_2, b.text_2, t),
            icon: mix(a.icon, b.icon, t),
            icon_dim: mix(a.icon_dim, b.icon_dim, t),
            accent: mix(a.accent, b.accent, t),
            on_accent: mix(a.on_accent, b.on_accent, t),
            fill: mix(a.fill, b.fill, t),
            track: mix(a.track, b.track, t),
            thumb: mix(a.thumb, b.thumb, t),
            play_bg: mix(a.play_bg, b.play_bg, t),
            play_icon: mix(a.play_icon, b.play_icon, t),
            pill: mix(a.pill, b.pill, t),
            pill_on: mix(a.pill_on, b.pill_on, t),
            placeholder: mix(a.placeholder, b.placeholder, t),
            placeholder_icon: mix(a.placeholder_icon, b.placeholder_icon, t),
            dark: b.dark,
        }
    }
}

pub const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

pub fn mix(c1: Color32, c2: Color32, t_raw: f32) -> Color32 {
    let t = t_raw.clamp(0.0, 1.0);
    let lerp = |a: u8, b: u8| -> u8 { (a as f32 + (b as f32 - a as f32) * t + 0.5) as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(c1.r(), c2.r()),
        lerp(c1.g(), c2.g()),
        lerp(c1.b(), c2.b()),
        lerp(c1.a(), c2.a()),
    )
}

pub fn scale_rgb(c: Color32, k: f32) -> Color32 {
    let sc = |v: u8| -> u8 { ((v as f32 * k + 0.5) as u32).min(255) as u8 };
    Color32::from_rgb(sc(c.r()), sc(c.g()), sc(c.b()))
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;
    let h = if delta < 1e-6 {
        0.0
    } else if (max - rf).abs() < 1e-6 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-6 {
        60.0 * ((bf - rf) / delta + 2.0)
    } else {
        60.0 * ((rf - gf) / delta + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { delta / max };
    (h, s, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Color32 {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0).rem_euclid(2.0) - 1.0).abs());
    let m = v - c;
    let (r, g, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    Color32::from_rgb(
        ((r + m) * 255.0 + 0.5) as u8,
        ((g + m) * 255.0 + 0.5) as u8,
        ((b + m) * 255.0 + 0.5) as u8,
    )
}

fn rel_lum(c: Color32) -> f64 {
    let lin = |v: u8| -> f64 {
        let f = v as f64 / 255.0;
        if f <= 0.04045 {
            f / 12.92
        } else {
            ((f + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

fn with_lum(c: Color32, target: f64, max_s: f32) -> Color32 {
    let (h, s, _) = rgb_to_hsv(c.r(), c.g(), c.b());
    let s = s.min(max_s);
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..18 {
        let mid = (lo + hi) * 0.5;
        if rel_lum(hsv_to_rgb(h, s, mid)) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    hsv_to_rgb(h, s, (lo + hi) * 0.5)
}

/// Port of Alisound's `coverStats` color extractor (12x12 quantized buckets).
pub fn cover_stats(img: &RgbaImage) -> CoverStats {
    let small = image::imageops::resize(img, 12, 12, image::imageops::FilterType::Triangle);
    let mut tot_r = 0u64;
    let mut tot_g = 0u64;
    let mut tot_b = 0u64;
    let mut buckets: HashMap<i32, [u64; 4]> = HashMap::new();
    let count = (12 * 12) as u64;

    for p in small.pixels() {
        let (r, g, b) = (p[0], p[1], p[2]);
        tot_r += r as u64;
        tot_g += g as u64;
        tot_b += b as u64;
        let (h, s, v) = rgb_to_hsv(r, g, b);
        let key = if s > 0.2 && v > 0.15 {
            ((h / 30.0) as i32) % 12
        } else {
            -1
        };
        let bk = buckets.entry(key).or_insert([0; 4]);
        bk[0] += r as u64;
        bk[1] += g as u64;
        bk[2] += b as u64;
        bk[3] += 1;
    }

    let avg = Color32::from_rgb(
        (tot_r / count) as u8,
        (tot_g / count) as u8,
        (tot_b / count) as u8,
    );
    let gray = buckets.get(&-1).copied().unwrap_or([0; 4]);
    let chroma_total: u64 = buckets
        .iter()
        .filter(|(k, _)| **k >= 0)
        .map(|(_, v)| v[3])
        .sum();

    let (chosen, neutral) = if chroma_total > gray[3] && chroma_total > 0 {
        let best = buckets
            .iter()
            .filter(|(k, _)| **k >= 0)
            .max_by(|(k1, a1), (k2, a2)| {
                let score = |k: i32, arr: &[u64; 4]| -> f32 {
                    let near = buckets.get(&((k + 1) % 12)).map(|x| x[3]).unwrap_or(0)
                        + buckets.get(&((k + 11) % 12)).map(|x| x[3]).unwrap_or(0);
                    arr[3] as f32 + 0.5 * near as f32
                };
                score(**k1, a1).total_cmp(&score(**k2, a2))
            })
            .map(|(_, v)| *v)
            .unwrap_or([tot_r, tot_g, tot_b, count]);
        (best, false)
    } else if gray[3] > 0 {
        (gray, true)
    } else {
        ([tot_r, tot_g, tot_b, count], true)
    };

    let c = chosen[3].max(1);
    let dom = Color32::from_rgb(
        (chosen[0] / c) as u8,
        (chosen[1] / c) as u8,
        (chosen[2] / c) as u8,
    );
    CoverStats { avg, dom, neutral }
}

pub fn palette_for(
    skin: SkinStyle,
    stats: Option<CoverStats>,
    yandex_theme: YandexTheme,
    dynamic_bg: bool,
) -> SkinPalette {
    let stats = if dynamic_bg { stats } else { None };
    match skin {
        SkinStyle::Mono => mono_palette(),
        SkinStyle::Spotify => spotify_palette(stats),
        SkinStyle::Yandex => yandex_palette(stats, yandex_theme.is_dark()),
        SkinStyle::SoundCloud => soundcloud_palette(),
    }
}

/// Matte monochrome dark theme from Alisound / bypass-tunnel.
pub fn mono_palette() -> SkinPalette {
    let bg = rgb(0x121212);
    let surface = rgb(0x1E1E1E);
    let card = rgb(0x272727);
    let accent = rgb(0xE2E2E2);
    let ink = rgb(0x121212);
    let text = rgb(0xF2F2F2);
    let text_2 = rgb(0x8F8F8F);
    SkinPalette {
        bg,
        bg_top: rgb(0x1A1A1A),
        bg_bottom: bg,
        surface,
        card,
        stroke: with_alpha(Color32::WHITE, 0.08),
        text,
        text_2,
        icon: text,
        icon_dim: text_2,
        accent,
        on_accent: ink,
        fill: accent,
        track: with_alpha(Color32::WHITE, 0.16),
        thumb: Color32::WHITE,
        play_bg: accent,
        play_icon: ink,
        pill: rgb(0x252525),
        pill_on: rgb(0x333333),
        placeholder: card,
        placeholder_icon: text_2,
        dark: true,
    }
}

pub fn spotify_palette(stats: Option<CoverStats>) -> SkinPalette {
    let bg = rgb(0x121212);
    let card = match stats {
        None => rgb(0x383838),
        Some(s) if s.neutral => with_lum(s.dom, 0.05, 0.12),
        Some(s) => with_lum(s.dom, 0.065, 0.9),
    };
    SkinPalette {
        bg,
        bg_top: mix(card, bg, 0.18),
        bg_bottom: bg,
        surface: rgb(0x222222),
        card: mix(card, Color32::WHITE, 0.05),
        stroke: with_alpha(Color32::WHITE, 0.08),
        text: Color32::WHITE,
        text_2: with_alpha(Color32::WHITE, 0.70),
        icon: Color32::WHITE,
        icon_dim: with_alpha(Color32::WHITE, 0.65),
        accent: rgb(0x1ED760),
        on_accent: Color32::BLACK,
        fill: Color32::WHITE,
        track: with_alpha(Color32::WHITE, 0.28),
        thumb: Color32::WHITE,
        play_bg: Color32::WHITE,
        play_icon: Color32::BLACK,
        pill: with_alpha(Color32::WHITE, 0.08),
        pill_on: with_alpha(Color32::WHITE, 0.18),
        placeholder: rgb(0x282828),
        placeholder_icon: rgb(0x7F7F7F),
        dark: true,
    }
}

pub fn yandex_palette(stats: Option<CoverStats>, dark: bool) -> SkinPalette {
    if dark {
        let bg = stats
            .map(|s| scale_rgb(s.avg, 0.50))
            .unwrap_or(rgb(0x191919));
        let surface = mix(bg, Color32::WHITE, 0.08);
        SkinPalette {
            bg,
            bg_top: mix(bg, Color32::WHITE, 0.06),
            bg_bottom: scale_rgb(bg, 0.80),
            surface,
            card: with_alpha(Color32::WHITE, 0.07),
            stroke: with_alpha(Color32::WHITE, 0.10),
            text: with_alpha(Color32::WHITE, 0.92),
            text_2: with_alpha(Color32::WHITE, 0.55),
            icon: with_alpha(Color32::WHITE, 0.88),
            icon_dim: with_alpha(Color32::WHITE, 0.52),
            accent: rgb(0xFFDD00),
            on_accent: Color32::BLACK,
            fill: rgb(0xFFDD00),
            track: with_alpha(Color32::WHITE, 0.20),
            thumb: Color32::WHITE,
            play_bg: rgb(0xFFDD00),
            play_icon: Color32::BLACK,
            pill: with_alpha(Color32::WHITE, 0.08),
            pill_on: with_alpha(Color32::WHITE, 0.18),
            placeholder: mix(bg, Color32::WHITE, 0.09),
            placeholder_icon: with_alpha(Color32::WHITE, 0.42),
            dark: true,
        }
    } else {
        let base = stats.map(|s| s.avg).unwrap_or(rgb(0xEAEAEA));
        let bg = mix(base, Color32::WHITE, 0.84);
        SkinPalette {
            bg,
            bg_top: mix(base, Color32::WHITE, 0.78),
            bg_bottom: mix(bg, Color32::WHITE, 0.3),
            surface: mix(bg, Color32::BLACK, 0.04),
            card: with_alpha(Color32::BLACK, 0.05),
            stroke: with_alpha(Color32::BLACK, 0.08),
            text: with_alpha(Color32::BLACK, 0.90),
            text_2: with_alpha(Color32::BLACK, 0.52),
            icon: with_alpha(Color32::BLACK, 0.85),
            icon_dim: with_alpha(Color32::BLACK, 0.48),
            accent: rgb(0xD4A800),
            on_accent: Color32::BLACK,
            fill: Color32::BLACK,
            track: with_alpha(Color32::BLACK, 0.14),
            thumb: Color32::BLACK,
            play_bg: rgb(0xFFDD00),
            play_icon: Color32::BLACK,
            pill: with_alpha(Color32::BLACK, 0.06),
            pill_on: with_alpha(Color32::BLACK, 0.14),
            placeholder: mix(bg, Color32::BLACK, 0.07),
            placeholder_icon: with_alpha(Color32::BLACK, 0.35),
            dark: false,
        }
    }
}

pub fn soundcloud_palette() -> SkinPalette {
    let bg = rgb(0x121212);
    let orange = rgb(0xFF5500);
    SkinPalette {
        bg,
        bg_top: rgb(0x1E1510),
        bg_bottom: bg,
        surface: rgb(0x1C1C1C),
        card: rgb(0x232323),
        stroke: with_alpha(Color32::WHITE, 0.09),
        text: Color32::WHITE,
        text_2: rgb(0xB8B8B8),
        icon: Color32::WHITE,
        icon_dim: rgb(0xA0A0A0),
        accent: orange,
        on_accent: Color32::WHITE,
        fill: orange,
        track: with_alpha(Color32::WHITE, 0.25),
        thumb: Color32::WHITE,
        play_bg: orange,
        play_icon: Color32::WHITE,
        pill: with_alpha(Color32::WHITE, 0.08),
        pill_on: with_alpha(orange, 0.24),
        placeholder: rgb(0x1E1E1E),
        placeholder_icon: rgb(0x7A7A7A),
        dark: true,
    }
}
