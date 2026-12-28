use crate::model::format_time;
use crate::theme::{SkinPalette, mix, with_alpha};
use egui::{
    Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};

#[derive(Clone, Copy)]
pub enum IconKind {
    Play,
    Pause,
    Prev,
    Next,
    Shuffle,
    Repeat,
    RepeatOne,
    Heart,
    HeartFilled,
    Volume,
    VolumeLow,
    Muted,
    Library,
    Queue,
    Lyrics,
    Sliders,
    Playlist,
    FolderPlus,
    Refresh,
    Close,
    Plus,
    Trash,
    ChevronUp,
    ChevronDown,
    PanelRight,
}

pub fn draw_logo_wave(painter: &Painter, rect: Rect, color: Color32, level: f32, stroke_w: f32) {
    let w = rect.width();
    let h = rect.height();
    let ox = rect.left();
    let oy = rect.top();
    let amp = 1.0 + level.clamp(0.0, 1.0) * 0.22;
    let map = |nx: f32, ny: f32| -> Pos2 {
        let dy = (ny - 54.0) * amp;
        pos2(ox + (nx / 108.0) * w, oy + ((54.0 + dy) / 108.0) * h)
    };
    let pts = vec![
        map(16.0, 54.0),
        map(31.0, 54.0),
        map(42.0, 70.0),
        map(54.0, 28.0),
        map(66.0, 64.0),
        map(75.0, 54.0),
        map(92.0, 54.0),
    ];
    let stroke = Stroke::new(stroke_w, color);
    for seg in pts.windows(2) {
        painter.line_segment([seg[0], seg[1]], stroke);
    }
    // Round caps by drawing tiny circles at endpoints and vertices
    let r = stroke_w * 0.5;
    for p in pts {
        painter.circle_filled(p, r, color);
    }
}

pub fn draw_icon(painter: &Painter, center: Pos2, size: f32, kind: IconKind, color: Color32) {
    let r = size * 0.5;
    let s = Stroke::new((size * 0.095).clamp(1.3, 2.2), color);
    let p = |x: f32, y: f32| pos2(center.x + x * r, center.y + y * r);

    match kind {
        IconKind::Play => {
            let pts = vec![p(-0.42, -0.62), p(0.62, 0.0), p(-0.42, 0.62)];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Pause => {
            let bw = r * 0.34;
            let bh = r * 1.18;
            let gap = r * 0.24;
            let cr = CornerRadius::same((bw * 0.35).max(1.0) as u8);
            painter.rect_filled(
                Rect::from_center_size(pos2(center.x - gap - bw * 0.5, center.y), vec2(bw, bh)),
                cr,
                color,
            );
            painter.rect_filled(
                Rect::from_center_size(pos2(center.x + gap + bw * 0.5, center.y), vec2(bw, bh)),
                cr,
                color,
            );
        }
        IconKind::Prev => {
            let bw = r * 0.22;
            painter.rect_filled(
                Rect::from_center_size(p(-0.56, 0.0), vec2(bw, r * 1.08)),
                CornerRadius::same(1),
                color,
            );
            let pts = vec![p(0.58, -0.54), p(-0.34, 0.0), p(0.58, 0.54)];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Next => {
            let bw = r * 0.22;
            painter.rect_filled(
                Rect::from_center_size(p(0.56, 0.0), vec2(bw, r * 1.08)),
                CornerRadius::same(1),
                color,
            );
            let pts = vec![p(-0.58, -0.54), p(0.34, 0.0), p(-0.58, 0.54)];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        IconKind::Shuffle => {
            painter.line_segment([p(-0.75, 0.42), p(-0.22, 0.42)], s);
            painter.line_segment([p(-0.22, 0.42), p(0.28, -0.42)], s);
            painter.line_segment([p(0.28, -0.42), p(0.75, -0.42)], s);
            painter.line_segment([p(-0.75, -0.42), p(-0.26, -0.42)], s);
            painter.line_segment([p(0.24, 0.42), p(0.75, 0.42)], s);
            painter.line_segment([p(-0.26, -0.42), p(-0.08, -0.14)], s);
            painter.line_segment([p(0.08, 0.14), p(0.24, 0.42)], s);
            // Arrowheads
            painter.line_segment([p(0.52, -0.66), p(0.76, -0.42)], s);
            painter.line_segment([p(0.52, -0.18), p(0.76, -0.42)], s);
            painter.line_segment([p(0.52, 0.18), p(0.76, 0.42)], s);
            painter.line_segment([p(0.52, 0.66), p(0.76, 0.42)], s);
        }
        IconKind::Repeat | IconKind::RepeatOne => {
            let rect = Rect::from_min_max(p(-0.72, -0.45), p(0.72, 0.45));
            painter.line_segment([pos2(rect.left() + r * 0.25, rect.top()), rect.right_top()], s);
            painter.line_segment([rect.left_bottom(), pos2(rect.right() - r * 0.25, rect.bottom())], s);
            painter.line_segment(
                [rect.left_top() + vec2(0.0, r * 0.25), rect.left_bottom() - vec2(0.0, r * 0.0)],
                s,
            );
            painter.line_segment(
                [rect.left_top() + vec2(0.0, r * 0.25), pos2(rect.left() + r * 0.25, rect.top())],
                s,
            );
            painter.line_segment(
                [rect.right_top(), rect.right_bottom() - vec2(0.0, r * 0.25)],
                s,
            );
            painter.line_segment(
                [rect.right_bottom() - vec2(0.0, r * 0.25), pos2(rect.right() - r * 0.25, rect.bottom())],
                s,
            );
            // Arrows
            painter.line_segment([p(0.52, -0.67), p(0.75, -0.45)], s);
            painter.line_segment([p(0.52, -0.23), p(0.75, -0.45)], s);
            painter.line_segment([p(-0.52, 0.67), p(-0.75, 0.45)], s);
            painter.line_segment([p(-0.52, 0.23), p(-0.75, 0.45)], s);
            if matches!(kind, IconKind::RepeatOne) {
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    "1",
                    FontId::proportional((size * 0.42).max(8.0)),
                    color,
                );
            }
        }
        IconKind::Heart | IconKind::HeartFilled => {
            let mut pts = Vec::with_capacity(28);
            for i in 0..28 {
                let t = (i as f32 / 28.0) * std::f32::consts::TAU;
                let x = 16.0 * t.sin().powi(3);
                let y = -(13.0 * t.cos()
                    - 5.0 * (2.0 * t).cos()
                    - 2.0 * (3.0 * t).cos()
                    - (4.0 * t).cos());
                pts.push(pos2(center.x + (x / 20.0) * r, center.y + ((y + 1.5) / 20.0) * r));
            }
            if matches!(kind, IconKind::HeartFilled) {
                painter.add(egui::Shape::closed_line(pts.clone(), Stroke::new(1.2, color)));
                // Simple fan fill via convex-ish path approximation using two circles + triangle
                painter.circle_filled(p(-0.34, -0.22), r * 0.38, color);
                painter.circle_filled(p(0.34, -0.22), r * 0.38, color);
                painter.add(egui::Shape::convex_polygon(
                    vec![p(-0.69, -0.06), p(0.69, -0.06), p(0.0, 0.68)],
                    color,
                    Stroke::NONE,
                ));
            } else {
                painter.add(egui::Shape::closed_line(pts, s));
            }
        }
        IconKind::Volume | IconKind::VolumeLow | IconKind::Muted => {
            let cone = vec![
                p(-0.72, -0.24),
                p(-0.38, -0.24),
                p(-0.02, -0.58),
                p(-0.02, 0.58),
                p(-0.38, 0.24),
                p(-0.72, 0.24),
            ];
            painter.add(egui::Shape::convex_polygon(cone, color, Stroke::NONE));
            if matches!(kind, IconKind::Muted) {
                painter.line_segment([p(0.24, -0.28), p(0.72, 0.28)], s);
                painter.line_segment([p(0.72, -0.28), p(0.24, 0.28)], s);
            } else {
                painter.line_segment([p(0.24, -0.25), p(0.34, 0.0)], s);
                painter.line_segment([p(0.34, 0.0), p(0.24, 0.25)], s);
                if matches!(kind, IconKind::Volume) {
                    painter.line_segment([p(0.48, -0.48), p(0.68, 0.0)], s);
                    painter.line_segment([p(0.68, 0.0), p(0.48, 0.48)], s);
                }
            }
        }
        IconKind::Library => {
            for i in -1..=1 {
                let y = i as f32 * 0.46;
                painter.line_segment([p(-0.68, y), p(0.68, y)], s);
            }
        }
        IconKind::Queue => {
            painter.line_segment([p(-0.70, -0.44), p(0.70, -0.44)], s);
            painter.line_segment([p(-0.70, 0.0), p(0.24, 0.0)], s);
            painter.line_segment([p(-0.70, 0.44), p(0.24, 0.44)], s);
            painter.add(egui::Shape::convex_polygon(
                vec![p(0.42, 0.0), p(0.76, 0.24), p(0.42, 0.48)],
                color,
                Stroke::NONE,
            ));
        }
        IconKind::Lyrics => {
            let rect = Rect::from_min_max(p(-0.68, -0.58), p(0.68, 0.36));
            painter.rect_stroke(rect, CornerRadius::same(3), s, StrokeKind::Inside);
            painter.line_segment([p(-0.42, -0.24), p(0.42, -0.24)], s);
            painter.line_segment([p(-0.42, 0.06), p(0.18, 0.06)], s);
            painter.line_segment([p(-0.22, 0.36), p(-0.42, 0.66)], s);
            painter.line_segment([p(-0.42, 0.66), p(0.06, 0.36)], s);
        }
        IconKind::Sliders => {
            let xs = [-0.46, 0.0, 0.46];
            let ys = [-0.20, 0.25, -0.35];
            for (x, y) in xs.into_iter().zip(ys) {
                painter.line_segment([p(x, -0.68), p(x, 0.68)], s);
                painter.circle_filled(p(x, y), r * 0.20, color);
            }
        }
        IconKind::Playlist => {
            painter.line_segment([p(-0.68, -0.44), p(0.32, -0.44)], s);
            painter.line_segment([p(-0.68, 0.0), p(0.32, 0.0)], s);
            painter.line_segment([p(-0.68, 0.44), p(0.02, 0.44)], s);
            painter.line_segment([p(0.44, 0.14), p(0.44, 0.68)], s);
            painter.line_segment([p(0.17, 0.41), p(0.71, 0.41)], s);
        }
        IconKind::FolderPlus => {
            let pts = vec![
                p(-0.72, -0.50),
                p(-0.18, -0.50),
                p(0.0, -0.30),
                p(0.72, -0.30),
                p(0.72, 0.56),
                p(-0.72, 0.56),
            ];
            painter.add(egui::Shape::closed_line(pts, s));
            painter.line_segment([p(0.0, -0.06), p(0.0, 0.34)], s);
            painter.line_segment([p(-0.20, 0.14), p(0.20, 0.14)], s);
        }
        IconKind::Refresh => {
            let rad = r * 0.58;
            let mut pts = Vec::new();
            for i in 0..=18 {
                let a = -0.3 + (i as f32 / 18.0) * std::f32::consts::PI * 1.65;
                pts.push(pos2(center.x + a.cos() * rad, center.y + a.sin() * rad));
            }
            painter.add(egui::Shape::line(pts.clone(), s));
            if let Some(&end) = pts.last() {
                painter.line_segment([end, end + vec2(-r * 0.24, -r * 0.18)], s);
                painter.line_segment([end, end + vec2(-r * 0.05, r * 0.28)], s);
            }
        }
        IconKind::Close => {
            painter.line_segment([p(-0.48, -0.48), p(0.48, 0.48)], s);
            painter.line_segment([p(0.48, -0.48), p(-0.48, 0.48)], s);
        }
        IconKind::Plus => {
            painter.line_segment([p(0.0, -0.56), p(0.0, 0.56)], s);
            painter.line_segment([p(-0.56, 0.0), p(0.56, 0.0)], s);
        }
        IconKind::Trash => {
            painter.line_segment([p(-0.62, -0.38), p(0.62, -0.38)], s);
            painter.line_segment([p(-0.22, -0.58), p(0.22, -0.58)], s);
            let body = Rect::from_min_max(p(-0.46, -0.36), p(0.46, 0.62));
            painter.rect_stroke(body, CornerRadius::same(2), s, StrokeKind::Inside);
            painter.line_segment([p(-0.16, -0.10), p(-0.16, 0.36)], s);
            painter.line_segment([p(0.16, -0.10), p(0.16, 0.36)], s);
        }
        IconKind::ChevronUp => {
            painter.line_segment([p(-0.48, 0.22), p(0.0, -0.26)], s);
            painter.line_segment([p(0.0, -0.26), p(0.48, 0.22)], s);
        }
        IconKind::ChevronDown => {
            painter.line_segment([p(-0.48, -0.22), p(0.0, 0.26)], s);
            painter.line_segment([p(0.0, 0.26), p(0.48, -0.22)], s);
        }
        IconKind::PanelRight => {
            let rect = Rect::from_min_max(p(-0.72, -0.56), p(0.72, 0.56));
            painter.rect_stroke(rect, CornerRadius::same(3), s, StrokeKind::Inside);
            painter.line_segment([p(0.20, -0.56), p(0.20, 0.56)], s);
        }
    }
}

pub fn icon_button(
    ui: &mut Ui,
    kind: IconKind,
    btn_size: f32,
    icon_size: f32,
    color: Color32,
    hover_bg: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(btn_size), Sense::click());
    if resp.hovered() {
        ui.painter().circle_filled(rect.center(), btn_size * 0.5, hover_bg);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let tint = if resp.is_pointer_button_down_on() {
        with_alpha(color, 0.65)
    } else {
        color
    };
    draw_icon(ui.painter(), rect.center(), icon_size, kind, tint);
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

pub fn play_circle_button(
    ui: &mut Ui,
    playing: bool,
    diameter: f32,
    bg: Color32,
    fg: Color32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let scale = if resp.is_pointer_button_down_on() {
        0.94
    } else if resp.hovered() {
        1.04
    } else {
        1.0
    };
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let rad = diameter * 0.5 * scale;
    ui.painter()
        .circle_filled(rect.center() + vec2(0.0, 2.0), rad, with_alpha(Color32::BLACK, 0.22));
    ui.painter().circle_filled(rect.center(), rad, bg);
    let icon_offset = if playing {
        Vec2::ZERO
    } else {
        vec2(diameter * 0.025, 0.0)
    };
    draw_icon(
        ui.painter(),
        rect.center() + icon_offset,
        diameter * 0.42,
        if playing {
            IconKind::Pause
        } else {
            IconKind::Play
        },
        fg,
    );
    resp
}

pub fn pill_button(
    ui: &mut Ui,
    label: &str,
    active: bool,
    pal: &SkinPalette,
) -> Response {
    let font = FontId::proportional(12.5);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), pal.text);
    let desired = vec2(galley.size().x + 22.0, 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if active {
        pal.accent
    } else if resp.hovered() {
        pal.pill_on
    } else {
        pal.pill
    };
    let fg = if active { pal.on_accent } else { pal.text };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(14), bg);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        fg,
    );
    resp
}

pub fn draw_cover(
    ui: &mut Ui,
    size: f32,
    rounding: u8,
    texture: Option<&TextureHandle>,
    pal: &SkinPalette,
    level: f32,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    // Soft ambient shadow
    ui.painter().rect_filled(
        rect.translate(vec2(0.0, 6.0)),
        CornerRadius::same(rounding),
        with_alpha(Color32::BLACK, if pal.dark { 0.35 } else { 0.14 }),
    );
    if let Some(tex) = texture {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(rounding), pal.placeholder);
        egui::Image::from_texture((tex.id(), rect.size()))
            .corner_radius(CornerRadius::same(rounding))
            .paint_at(ui, rect);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(rounding),
            Stroke::new(1.0, pal.stroke),
            StrokeKind::Inside,
        );
    } else {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(rounding), pal.placeholder);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(rounding),
            Stroke::new(1.0, pal.stroke),
            StrokeKind::Inside,
        );
        // Subtle glow circle like D · Mono icon
        ui.painter().circle_filled(
            rect.center(),
            size * 0.24,
            with_alpha(pal.text, 0.06),
        );
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.56));
        draw_logo_wave(
            ui.painter(),
            icon_rect,
            pal.placeholder_icon,
            level,
            (size * 0.032).clamp(2.5, 9.0),
        );
    }
    rect
}

/// Interactive line seekbar; returns `Some(target_frac)` when clicked or released/dragged.
pub fn seekbar(
    ui: &mut Ui,
    width: f32,
    progress: f32,
    duration_sec: f64,
    pal: &SkinPalette,
) -> Option<f32> {
    let height = 22.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    if hovered || dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut target_frac = None;
    let pointer_frac = resp.interact_pointer_pos().map(|p| {
        ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)
    });
    if (dragging || resp.clicked())
        && let Some(f) = pointer_frac
    {
        target_frac = Some(f);
    }

    let display_frac = if dragging {
        pointer_frac.unwrap_or(progress)
    } else {
        progress
    }
    .clamp(0.0, 1.0);

    let track_h = if hovered || dragging { 5.0 } else { 3.5 };
    let cy = rect.center().y;
    let track_rect = Rect::from_min_max(
        pos2(rect.left(), cy - track_h * 0.5),
        pos2(rect.right(), cy + track_h * 0.5),
    );
    ui.painter()
        .rect_filled(track_rect, CornerRadius::same(4), pal.track);

    let fill_x = rect.left() + rect.width() * display_frac;
    let fill_rect = Rect::from_min_max(track_rect.left_top(), pos2(fill_x, track_rect.bottom()));
    ui.painter()
        .rect_filled(fill_rect, CornerRadius::same(4), pal.fill);

    if hovered || dragging {
        ui.painter()
            .circle_filled(pos2(fill_x, cy), 6.0, pal.thumb);
    }

    // Hover timestamp tooltip
    if hovered
        && duration_sec > 0.0
        && let Some(hp) = resp.hover_pos()
    {
        let f = ((hp.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let tip = format_time(duration_sec * f as f64);
        let tip_pos = pos2(hp.x, rect.top() - 8.0);
        ui.painter().text(
            tip_pos,
            Align2::CENTER_BOTTOM,
            tip,
            FontId::proportional(11.0),
            pal.text_2,
        );
    }

    target_frac
}

/// Real RMS waveform seekbar (used by SoundCloud skin & optional waveform mode).
pub fn waveform_seekbar(
    ui: &mut Ui,
    width: f32,
    height: f32,
    peaks: &[f32],
    progress: f32,
    duration_sec: f64,
    pal: &SkinPalette,
    live_level: f32,
) -> Option<f32> {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    if hovered || dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let mut target_frac = None;
    let pointer_frac = resp.interact_pointer_pos().map(|p| {
        ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)
    });
    if (dragging || resp.clicked())
        && let Some(f) = pointer_frac
    {
        target_frac = Some(f);
    }

    let display_frac = if dragging {
        pointer_frac.unwrap_or(progress)
    } else {
        progress
    }
    .clamp(0.0, 1.0);

    let hover_frac = resp.hover_pos().map(|p| {
        ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0)
    });

    let bars = if peaks.is_empty() { 72 } else { peaks.len() };
    let gap = 2.0f32;
    let bar_w = ((rect.width() - gap * (bars.saturating_sub(1)) as f32) / bars as f32).max(1.5);
    let baseline = rect.top() + rect.height() * 0.66;
    let top_max = rect.height() * 0.58;
    let bot_max = rect.height() * 0.24;

    for i in 0..bars {
        let frac = (i as f32 + 0.5) / bars as f32;
        let base_amp = if peaks.is_empty() {
            // Subtle deterministic placeholder wave before real RMS finishes decoding
            let x = i as f32 * 0.43;
            0.22 + 0.45 * (x.sin().abs() * 0.6 + (x * 0.37).cos().abs() * 0.4)
        } else {
            peaks[i]
        };
        let boost = if (frac - display_frac).abs() < 0.02 {
            1.0 + live_level * 0.16
        } else {
            1.0
        };
        let amp = (base_amp * boost).clamp(0.08, 1.0);

        let x = rect.left() + i as f32 * (bar_w + gap);
        let played = frac <= display_frac;
        let in_preview = hover_frac
            .map(|hf| hf > display_frac && frac > display_frac && frac <= hf)
            .unwrap_or(false);

        let col_top = if played {
            pal.fill
        } else if in_preview {
            mix(pal.fill, pal.track, 0.5)
        } else {
            with_alpha(pal.text, 0.30)
        };
        let col_bot = with_alpha(col_top, if played { 0.42 } else { 0.24 });

        let top_rect = Rect::from_min_max(
            pos2(x, baseline - amp * top_max),
            pos2(x + bar_w, baseline - 0.5),
        );
        let bot_rect = Rect::from_min_max(
            pos2(x, baseline + 1.0),
            pos2(x + bar_w, baseline + 1.0 + amp * bot_max),
        );
        ui.painter()
            .rect_filled(top_rect, CornerRadius::same(1), col_top);
        ui.painter()
            .rect_filled(bot_rect, CornerRadius::same(1), col_bot);
    }

    // Playhead line
    let px = rect.left() + rect.width() * display_frac;
    ui.painter().line_segment(
        [pos2(px, rect.top() + 2.0), pos2(px, rect.bottom() - 2.0)],
        Stroke::new(1.5, pal.thumb),
    );

    if hovered
        && duration_sec > 0.0
        && let Some(hf) = hover_frac
        && let Some(hp) = resp.hover_pos()
    {
        ui.painter().text(
            pos2(hp.x, rect.top() - 4.0),
            Align2::CENTER_BOTTOM,
            format_time(duration_sec * hf as f64),
            FontId::proportional(11.0),
            pal.text_2,
        );
    }

    target_frac
}

pub fn volume_slider(
    ui: &mut Ui,
    width: f32,
    value: f32,
    pal: &SkinPalette,
) -> Option<f32> {
    let height = 20.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    if hovered || dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut changed = None;
    if (dragging || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        changed = Some(((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0));
    }
    let val = changed.unwrap_or(value).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let track_h = 3.5;
    let track_rect = Rect::from_min_max(
        pos2(rect.left(), cy - track_h * 0.5),
        pos2(rect.right(), cy + track_h * 0.5),
    );
    ui.painter()
        .rect_filled(track_rect, CornerRadius::same(3), pal.track);
    let fx = rect.left() + rect.width() * val;
    ui.painter().rect_filled(
        Rect::from_min_max(track_rect.left_top(), pos2(fx, track_rect.bottom())),
        CornerRadius::same(3),
        if hovered || dragging { pal.accent } else { pal.icon },
    );
    ui.painter()
        .circle_filled(pos2(fx, cy), if hovered || dragging { 5.5 } else { 4.2 }, pal.thumb);
    changed
}
