use crate::model::format_time;
use crate::theme::{SkinPalette, mix, with_alpha};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Response, Sense,
    Shape, Stroke, StrokeKind, TextureHandle, Ui, Vec2, epaint::Vertex, pos2, vec2,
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
    Back,
    Search,
    MoreV,
    HeartOff,
    PlusCircle,
    CheckCircle,
    LyricsY,
    ListBullets,
    QueueList,
    Comment,
    Gear,
}

pub fn font_reg(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn font_med(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn font_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::monospace(size)
}

fn cubic_points(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2, steps: usize) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(steps);
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let u = 1.0 - t;
        let x = u * u * u * p0.x
            + 3.0 * u * u * t * p1.x
            + 3.0 * u * t * t * p2.x
            + t * t * t * p3.x;
        let y = u * u * u * p0.y
            + 3.0 * u * u * t * p1.y
            + 3.0 * u * t * t * p2.y
            + t * t * t * p3.y;
        out.push(pos2(x, y));
    }
    out
}

fn draw_polyline_round(painter: &Painter, pts: Vec<Pos2>, stroke: Stroke) {
    if pts.len() < 2 {
        return;
    }
    painter.add(Shape::line(pts, stroke));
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
        map(14.0, 54.0),
        map(30.0, 54.0),
        map(42.0, 72.0),
        map(54.0, 26.0),
        map(66.0, 65.0),
        map(76.0, 54.0),
        map(94.0, 54.0),
    ];
    let opaque = Color32::from_rgb(color.r(), color.g(), color.b());
    let stroke = Stroke::new(stroke_w, opaque);
    painter.add(Shape::line(pts.clone(), stroke));
    let r = stroke_w * 0.5;
    for p in pts {
        painter.circle_filled(p, r, opaque);
    }
}

/// Crisp cubic-Bezier vector icon painter based on Alisound's 24×24 viewBox paths.
pub fn draw_icon(painter: &Painter, center: Pos2, size: f32, kind: IconKind, color: Color32) {
    let sc = size / 24.0;
    let ox = center.x - 12.0 * sc;
    let oy = center.y - 12.0 * sc;
    let pt = |x: f32, y: f32| pos2(ox + x * sc, oy + y * sc);
    let sw = (1.9 * sc).clamp(1.25, 2.3);
    let s = Stroke::new(sw, color);

    match kind {
        IconKind::Play => {
            painter.add(Shape::convex_polygon(
                vec![pt(7.2, 4.4), pt(20.0, 12.0), pt(7.2, 19.6)],
                color,
                Stroke::NONE,
            ));
        }
        IconKind::Pause => {
            let cr = CornerRadius::same((1.6 * sc).max(1.0) as u8);
            painter.rect_filled(Rect::from_min_max(pt(6.2, 4.6), pt(10.0, 19.4)), cr, color);
            painter.rect_filled(Rect::from_min_max(pt(14.0, 4.6), pt(17.8, 19.4)), cr, color);
        }
        IconKind::Next => {
            painter.add(Shape::convex_polygon(
                vec![pt(5.5, 4.6), pt(16.2, 12.0), pt(5.5, 19.4)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_min_max(pt(16.9, 4.6), pt(19.3, 19.4)),
                CornerRadius::same(1),
                color,
            );
        }
        IconKind::Prev => {
            painter.add(Shape::convex_polygon(
                vec![pt(18.5, 4.6), pt(7.8, 12.0), pt(18.5, 19.4)],
                color,
                Stroke::NONE,
            ));
            painter.rect_filled(
                Rect::from_min_max(pt(4.7, 4.6), pt(7.1, 19.4)),
                CornerRadius::same(1),
                color,
            );
        }
        IconKind::Shuffle => {
            // Exact smooth S-curves from Alisound Icons.kt
            let mut p1 = vec![pt(3.0, 7.0), pt(6.0, 7.0)];
            p1.extend(cubic_points(pt(6.0, 7.0), pt(9.4, 7.0), pt(10.6, 9.4), pt(12.0, 12.0), 10));
            p1.extend(cubic_points(pt(12.0, 12.0), pt(13.4, 14.6), pt(14.6, 17.0), pt(18.0, 17.0), 10));
            p1.push(pt(20.6, 17.0));
            draw_polyline_round(painter, p1, s);
            draw_polyline_round(painter, vec![pt(18.2, 14.4), pt(20.8, 17.0), pt(18.2, 19.6)], s);

            let mut p2 = vec![pt(3.0, 17.0), pt(6.0, 17.0)];
            p2.extend(cubic_points(pt(6.0, 17.0), pt(8.0, 17.0), pt(9.2, 16.2), pt(10.2, 14.9), 8));
            draw_polyline_round(painter, p2, s);

            let mut p3 = vec![pt(13.8, 9.1)];
            p3.extend(cubic_points(pt(13.8, 9.1), pt(14.8, 7.8), pt(16.0, 7.0), pt(18.0, 7.0), 8));
            p3.push(pt(20.6, 7.0));
            draw_polyline_round(painter, p3, s);
            draw_polyline_round(painter, vec![pt(18.2, 4.4), pt(20.8, 7.0), pt(18.2, 9.6)], s);
        }
        IconKind::Repeat | IconKind::RepeatOne => {
            let mut top = vec![pt(4.0, 11.2), pt(4.0, 9.6)];
            top.extend(cubic_points(pt(4.0, 9.6), pt(4.0, 7.6), pt(5.6, 6.0), pt(7.6, 6.0), 8));
            top.push(pt(19.2, 6.0));
            draw_polyline_round(painter, top, s);
            draw_polyline_round(painter, vec![pt(16.6, 3.4), pt(19.2, 6.0), pt(16.6, 8.6)], s);

            let mut bot = vec![pt(20.0, 12.8), pt(20.0, 14.4)];
            bot.extend(cubic_points(pt(20.0, 14.4), pt(20.0, 16.4), pt(18.4, 18.0), pt(16.4, 18.0), 8));
            bot.push(pt(4.8, 18.0));
            draw_polyline_round(painter, bot, s);
            draw_polyline_round(painter, vec![pt(7.4, 15.4), pt(4.8, 18.0), pt(7.4, 20.6)], s);

            if matches!(kind, IconKind::RepeatOne) {
                draw_polyline_round(
                    painter,
                    vec![pt(10.6, 10.6), pt(12.4, 9.5), pt(12.4, 14.7)],
                    Stroke::new((1.7 * sc).max(1.2), color),
                );
            }
        }
        IconKind::Heart | IconKind::HeartFilled => {
            let mut pts = Vec::with_capacity(48);
            pts.push(pt(12.0, 20.3));
            pts.extend(cubic_points(pt(12.0, 20.3), pt(12.0, 20.3), pt(3.2, 14.6), pt(3.2, 8.9), 10));
            pts.extend(cubic_points(pt(3.2, 8.9), pt(3.2, 6.1), pt(5.4, 4.2), pt(7.9, 4.2), 8));
            pts.extend(cubic_points(pt(7.9, 4.2), pt(9.6, 4.2), pt(11.1, 5.1), pt(12.0, 6.5), 6));
            pts.extend(cubic_points(pt(12.0, 6.5), pt(12.9, 5.1), pt(14.4, 4.2), pt(16.1, 4.2), 6));
            pts.extend(cubic_points(pt(16.1, 4.2), pt(18.6, 4.2), pt(20.8, 6.1), pt(20.8, 8.9), 8));
            pts.extend(cubic_points(pt(20.8, 8.9), pt(20.8, 14.6), pt(12.0, 20.3), pt(12.0, 20.3), 10));
            if matches!(kind, IconKind::HeartFilled) {
                // Smooth fan mesh fill centered inside the heart
                let mut mesh = Mesh::default();
                let hub = pt(12.0, 11.4);
                mesh.vertices.push(Vertex {
                    pos: hub,
                    uv: pos2(0.0, 0.0),
                    color,
                });
                for &p in &pts {
                    mesh.vertices.push(Vertex {
                        pos: p,
                        uv: pos2(0.0, 0.0),
                        color,
                    });
                }
                for i in 1..(pts.len() as u32) {
                    mesh.add_triangle(0, i, i + 1);
                }
                mesh.add_triangle(0, pts.len() as u32, 1);
                painter.add(Shape::mesh(mesh));
            } else {
                painter.add(Shape::closed_line(pts, s));
            }
        }
        IconKind::Volume | IconKind::VolumeLow | IconKind::Muted => {
            painter.add(Shape::convex_polygon(
                vec![
                    pt(3.5, 9.0),
                    pt(7.8, 9.0),
                    pt(12.2, 5.0),
                    pt(12.2, 19.0),
                    pt(7.8, 15.0),
                    pt(3.5, 15.0),
                ],
                color,
                Stroke::NONE,
            ));
            if matches!(kind, IconKind::Muted) {
                draw_polyline_round(painter, vec![pt(15.5, 9.0), pt(20.5, 15.0)], s);
                draw_polyline_round(painter, vec![pt(20.5, 9.0), pt(15.5, 15.0)], s);
            } else {
                let wave1 = cubic_points(pt(15.2, 8.6), pt(16.8, 10.2), pt(16.8, 13.8), pt(15.2, 15.4), 8);
                let mut w1 = vec![pt(15.2, 8.6)];
                w1.extend(wave1);
                draw_polyline_round(painter, w1, s);
                if matches!(kind, IconKind::Volume) {
                    let wave2 = cubic_points(pt(17.8, 5.8), pt(21.4, 9.2), pt(21.4, 14.8), pt(17.8, 18.2), 10);
                    let mut w2 = vec![pt(17.8, 5.8)];
                    w2.extend(wave2);
                    draw_polyline_round(painter, w2, s);
                }
            }
        }
        IconKind::Queue => {
            draw_polyline_round(painter, vec![pt(4.0, 6.5), pt(20.0, 6.5)], s);
            draw_polyline_round(painter, vec![pt(4.0, 12.0), pt(13.5, 12.0)], s);
            draw_polyline_round(painter, vec![pt(4.0, 17.5), pt(13.5, 17.5)], s);
            painter.add(Shape::convex_polygon(
                vec![pt(16.0, 11.4), pt(20.6, 14.7), pt(16.0, 18.0)],
                color,
                Stroke::NONE,
            ));
        }
        IconKind::Lyrics => {
            let rect = Rect::from_min_max(pt(4.0, 4.5), pt(20.0, 16.0));
            painter.rect_stroke(rect, CornerRadius::same((3.0 * sc) as u8), s, StrokeKind::Inside);
            draw_polyline_round(painter, vec![pt(7.5, 8.6), pt(16.5, 8.6)], s);
            draw_polyline_round(painter, vec![pt(7.5, 12.2), pt(13.5, 12.2)], s);
            draw_polyline_round(painter, vec![pt(9.0, 16.0), pt(7.0, 19.8), pt(12.2, 16.0)], s);
        }
        IconKind::Sliders => {
            for (x, y) in [(6.5, 9.5), (12.0, 14.8), (17.5, 8.2)] {
                draw_polyline_round(painter, vec![pt(x, 4.2), pt(x, 19.8)], s);
                painter.circle_filled(pt(x, y), 2.3 * sc, color);
            }
        }
        IconKind::Playlist => {
            draw_polyline_round(painter, vec![pt(4.0, 6.5), pt(15.5, 6.5)], s);
            draw_polyline_round(painter, vec![pt(4.0, 12.0), pt(15.5, 12.0)], s);
            draw_polyline_round(painter, vec![pt(4.0, 17.5), pt(11.5, 17.5)], s);
            draw_polyline_round(painter, vec![pt(17.5, 13.0), pt(17.5, 20.0)], s);
            draw_polyline_round(painter, vec![pt(14.0, 16.5), pt(21.0, 16.5)], s);
        }
        IconKind::FolderPlus => {
            let pts = vec![
                pt(3.5, 6.2),
                pt(9.8, 6.2),
                pt(11.8, 8.6),
                pt(20.5, 8.6),
                pt(20.5, 18.6),
                pt(3.5, 18.6),
            ];
            painter.add(Shape::closed_line(pts, s));
            draw_polyline_round(painter, vec![pt(12.0, 11.4), pt(12.0, 16.2)], s);
            draw_polyline_round(painter, vec![pt(9.6, 13.8), pt(14.4, 13.8)], s);
        }
        IconKind::Refresh => {
            let c = pt(12.0, 12.0);
            let rad = 7.4 * sc;
            let mut pts = Vec::with_capacity(22);
            for i in 0..=20 {
                let a = -0.35 + (i as f32 / 20.0) * std::f32::consts::PI * 1.62;
                pts.push(pos2(c.x + a.cos() * rad, c.y + a.sin() * rad));
            }
            draw_polyline_round(painter, pts.clone(), s);
            if let Some(&end) = pts.last() {
                draw_polyline_round(
                    painter,
                    vec![end + vec2(-3.2 * sc, -1.6 * sc), end, end + vec2(-0.2 * sc, 3.4 * sc)],
                    s,
                );
            }
        }
        IconKind::Close => {
            draw_polyline_round(painter, vec![pt(6.2, 6.2), pt(17.8, 17.8)], s);
            draw_polyline_round(painter, vec![pt(17.8, 6.2), pt(6.2, 17.8)], s);
        }
        IconKind::Plus => {
            draw_polyline_round(painter, vec![pt(12.0, 5.0), pt(12.0, 19.0)], s);
            draw_polyline_round(painter, vec![pt(5.0, 12.0), pt(19.0, 12.0)], s);
        }
        IconKind::Trash => {
            draw_polyline_round(painter, vec![pt(4.5, 7.2), pt(19.5, 7.2)], s);
            draw_polyline_round(painter, vec![pt(9.2, 4.5), pt(14.8, 4.5)], s);
            let body = Rect::from_min_max(pt(6.4, 7.4), pt(17.6, 19.6));
            painter.rect_stroke(body, CornerRadius::same((2.0 * sc) as u8), s, StrokeKind::Inside);
            draw_polyline_round(painter, vec![pt(10.0, 10.6), pt(10.0, 16.4)], s);
            draw_polyline_round(painter, vec![pt(14.0, 10.6), pt(14.0, 16.4)], s);
        }
        IconKind::ChevronUp => {
            draw_polyline_round(painter, vec![pt(6.5, 14.5), pt(12.0, 9.0), pt(17.5, 14.5)], s);
        }
        IconKind::ChevronDown => {
            draw_polyline_round(painter, vec![pt(6.5, 9.5), pt(12.0, 15.0), pt(17.5, 9.5)], s);
        }
        IconKind::Back => {
            draw_polyline_round(painter, vec![pt(14.5, 6.0), pt(8.5, 12.0), pt(14.5, 18.0)], s);
        }
        IconKind::Search => {
            painter.circle_stroke(pt(10.6, 10.6), 5.6 * sc, s);
            draw_polyline_round(painter, vec![pt(14.9, 14.9), pt(19.4, 19.4)], s);
        }
        IconKind::MoreV => {
            painter.circle_filled(pt(12.0, 5.5), 1.8 * sc, color);
            painter.circle_filled(pt(12.0, 12.0), 1.8 * sc, color);
            painter.circle_filled(pt(12.0, 18.5), 1.8 * sc, color);
        }
        IconKind::HeartOff => {
            let mut pts = Vec::with_capacity(48);
            pts.push(pt(12.0, 20.3));
            pts.extend(cubic_points(pt(12.0, 20.3), pt(12.0, 20.3), pt(3.2, 14.6), pt(3.2, 8.9), 10));
            pts.extend(cubic_points(pt(3.2, 8.9), pt(3.2, 6.1), pt(5.4, 4.2), pt(7.9, 4.2), 8));
            pts.extend(cubic_points(pt(7.9, 4.2), pt(9.6, 4.2), pt(11.1, 5.1), pt(12.0, 6.5), 6));
            pts.extend(cubic_points(pt(12.0, 6.5), pt(12.9, 5.1), pt(14.4, 4.2), pt(16.1, 4.2), 6));
            pts.extend(cubic_points(pt(16.1, 4.2), pt(18.6, 4.2), pt(20.8, 6.1), pt(20.8, 8.9), 8));
            pts.extend(cubic_points(pt(20.8, 8.9), pt(20.8, 14.6), pt(12.0, 20.3), pt(12.0, 20.3), 10));
            painter.add(Shape::closed_line(pts, s));
            draw_polyline_round(painter, vec![pt(4.2, 3.6), pt(19.8, 20.4)], s);
        }
        IconKind::PlusCircle => {
            let thin = Stroke::new((1.5 * sc).clamp(1.2, 2.0), color);
            painter.circle_stroke(pt(12.0, 12.0), 10.0 * sc, thin);
            draw_polyline_round(painter, vec![pt(12.0, 7.2), pt(12.0, 16.8)], thin);
            draw_polyline_round(painter, vec![pt(7.2, 12.0), pt(16.8, 12.0)], thin);
        }
        IconKind::CheckCircle => {
            painter.circle_filled(pt(12.0, 12.0), 10.4 * sc, color);
            let check_s = Stroke::new((2.0 * sc).clamp(1.4, 2.4), Color32::from_rgb(0x10, 0x10, 0x10));
            draw_polyline_round(painter, vec![pt(7.2, 12.4), pt(10.5, 15.6), pt(16.8, 9.2)], check_s);
        }
        IconKind::LyricsY => {
            draw_polyline_round(painter, vec![pt(4.5, 6.0), pt(4.5, 4.5), pt(15.5, 4.5), pt(15.5, 6.0)], s);
            draw_polyline_round(painter, vec![pt(10.0, 4.5), pt(10.0, 19.5)], s);
            draw_polyline_round(painter, vec![pt(14.2, 10.5), pt(20.0, 10.5)], s);
            draw_polyline_round(painter, vec![pt(14.2, 15.0), pt(20.0, 15.0)], s);
            draw_polyline_round(painter, vec![pt(10.0, 19.5), pt(20.0, 19.5)], s);
        }
        IconKind::ListBullets => {
            for y in [6.5, 12.0, 17.5] {
                painter.circle_filled(pt(5.0, y), 1.6 * sc, color);
                draw_polyline_round(painter, vec![pt(9.8, y), pt(20.5, y)], s);
            }
        }
        IconKind::QueueList => {
            draw_polyline_round(painter, vec![pt(4.0, 6.5), pt(20.0, 6.5)], s);
            draw_polyline_round(painter, vec![pt(4.0, 12.0), pt(20.0, 12.0)], s);
            draw_polyline_round(painter, vec![pt(4.0, 17.5), pt(13.0, 17.5)], s);
            painter.add(Shape::convex_polygon(
                vec![pt(16.0, 14.6), pt(21.0, 17.5), pt(16.0, 20.4)],
                color,
                Stroke::NONE,
            ));
        }
        IconKind::Comment => {
            let rect = Rect::from_min_max(pt(3.6, 4.4), pt(20.4, 16.4));
            painter.rect_stroke(rect, CornerRadius::same((2.2 * sc) as u8), s, StrokeKind::Inside);
            draw_polyline_round(painter, vec![pt(8.2, 9.0), pt(15.8, 9.0)], s);
            draw_polyline_round(painter, vec![pt(8.2, 12.2), pt(13.8, 12.2)], s);
            draw_polyline_round(painter, vec![pt(8.0, 16.4), pt(6.0, 20.2), pt(11.4, 16.4)], s);
        }
        IconKind::Gear => {
            let c = pt(12.0, 12.0);
            painter.circle_stroke(c, 3.1 * sc, s);
            painter.circle_stroke(c, 6.4 * sc, Stroke::new((1.65 * sc).clamp(1.2, 2.1), color));
            for i in 0..8 {
                let a = (i as f32 / 8.0) * std::f32::consts::TAU;
                let p0 = pos2(c.x + a.cos() * 6.5 * sc, c.y + a.sin() * 6.5 * sc);
                let p1 = pos2(c.x + a.cos() * 9.0 * sc, c.y + a.sin() * 9.0 * sc);
                painter.line_segment([p0, p1], Stroke::new((2.1 * sc).clamp(1.4, 2.6), color));
            }
        }
    }
}

/// Paints a smooth radial ambient glow halo using a triangle fan mesh.
pub fn paint_radial_glow(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    alpha: f32,
) {
    let steps = 40;
    let mut mesh = Mesh::default();
    let inner = with_alpha(color, alpha);
    let outer = with_alpha(color, 0.0);
    mesh.vertices.push(Vertex {
        pos: center,
        uv: pos2(0.0, 0.0),
        color: inner,
    });
    for i in 0..steps {
        let a = (i as f32 / steps as f32) * std::f32::consts::TAU;
        mesh.vertices.push(Vertex {
            pos: pos2(center.x + a.cos() * radius, center.y + a.sin() * radius),
            uv: pos2(0.0, 0.0),
            color: outer,
        });
    }
    for i in 1..steps {
        mesh.add_triangle(0, i as u32, (i + 1) as u32);
    }
    mesh.add_triangle(0, steps as u32, 1);
    painter.add(Shape::mesh(mesh));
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
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("hov"), resp.hovered());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if hover_t > 0.01 {
        let bg = with_alpha(hover_bg, (hover_bg.a() as f32 / 255.0) * hover_t);
        ui.painter()
            .circle_filled(rect.center(), btn_size * 0.5, bg);
    }
    let scale = if resp.is_pointer_button_down_on() {
        0.90
    } else {
        1.0
    };
    let tint = if resp.is_pointer_button_down_on() {
        with_alpha(color, 0.72)
    } else {
        color
    };
    draw_icon(ui.painter(), rect.center(), icon_size * scale, kind, tint);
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
    let hover_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("play_hov"), resp.hovered());
    let down_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("play_dn"), resp.is_pointer_button_down_on());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let scale = 1.0 + hover_t * 0.055 - down_t * 0.09;
    let rad = diameter * 0.5 * scale;
    // Soft ambient drop shadow
    paint_radial_glow(
        ui.painter(),
        rect.center() + vec2(0.0, 5.0),
        rad * 1.45,
        Color32::BLACK,
        0.28,
    );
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

/// Soft drifting multi-orb cover backdrop that breathes gently in rhythm with `level`.
pub fn paint_reactive_bg(
    painter: &Painter,
    rect: Rect,
    c1: Color32,
    c2: Color32,
    c3: Color32,
    phase: f32,
    level: f32,
    dark: bool,
) {
    let min_dim = rect.width().min(rect.height()).max(320.0);
    let max_dim = rect.width().max(rect.height()).max(480.0);
    let pulse = 1.0 + level.clamp(0.0, 1.0) * 0.28;
    let base_alpha = if dark { 0.16 } else { 0.12 };
    let beat_alpha = level.clamp(0.0, 1.0) * if dark { 0.12 } else { 0.08 };

    let orbs = [
        (
            pos2(
                rect.center().x + (phase * 0.45).sin() * min_dim * 0.22,
                rect.top() + rect.height() * 0.26 + (phase * 0.35).cos() * min_dim * 0.10,
            ),
            max_dim * 0.56 * pulse,
            c1,
            base_alpha + beat_alpha,
        ),
        (
            pos2(
                rect.center().x - (phase * 0.32 + 1.4).cos() * min_dim * 0.26,
                rect.top() + rect.height() * 0.56 + (phase * 0.28).sin() * min_dim * 0.14,
            ),
            max_dim * 0.48 * (1.0 + level * 0.20),
            c2,
            base_alpha * 0.85 + beat_alpha * 0.8,
        ),
        (
            pos2(
                rect.center().x + (phase * 0.25 + 2.7).sin() * min_dim * 0.18,
                rect.bottom() - rect.height() * 0.22 + (phase * 0.40).cos() * min_dim * 0.08,
            ),
            max_dim * 0.42 * (1.0 + level * 0.16),
            c3,
            base_alpha * 0.65 + beat_alpha * 0.6,
        ),
    ];

    for (center, radius, color, alpha) in orbs {
        paint_radial_glow(painter, center, radius, color, alpha.min(0.36));
    }
}

pub fn pill_button(ui: &mut Ui, label: &str, active: bool, pal: &SkinPalette) -> Response {
    let font = font_med(12.5);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font.clone(), pal.text);
    let desired = vec2(galley.size().x + 22.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let hov_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("ph"), resp.hovered());
    let act_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("pa"), active);
    let dn_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("pd"), resp.is_pointer_button_down_on());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Soft Telegram-style minimal matte tint (no harsh neon blobs!)
    let base_idle = mix(pal.surface, pal.text, 0.055);
    let base_hov = mix(pal.surface, pal.text, 0.11);
    let idle_bg = mix(base_idle, base_hov, hov_t);
    let active_bg = mix(pal.surface, pal.accent, if pal.dark { 0.22 } else { 0.26 });
    let bg = mix(idle_bg, active_bg, act_t);
    let bg = mix(bg, pal.surface, dn_t * 0.20);

    let fg = mix(
        mix(pal.text_2, pal.text, 0.72 + hov_t * 0.28),
        if pal.dark { pal.accent } else { pal.text },
        act_t,
    );
    let border_col = mix(
        pal.stroke,
        mix(pal.surface, pal.accent, 0.42),
        act_t,
    );

    ui.painter()
        .rect_filled(rect, CornerRadius::same(10), bg);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(10),
        Stroke::new(1.0, border_col),
        StrokeKind::Inside,
    );
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, label, font, fg);
    resp
}

/// Custom animated Telegram-style toggle switch (single line).
pub fn toggle_row(ui: &mut Ui, label: &str, value: &mut bool, pal: &SkinPalette) -> bool {
    toggle_row_desc(ui, label, "", value, pal)
}

/// Custom animated Telegram-style toggle switch with optional quiet subtitle.
pub fn toggle_row_desc(
    ui: &mut Ui,
    label: &str,
    desc: &str,
    value: &mut bool,
    pal: &SkinPalette,
) -> bool {
    let has_desc = !desc.is_empty();
    let h = if has_desc { 46.0 } else { 32.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let changed = resp.clicked();
    if changed {
        *value = !*value;
    }
    let t = ui.ctx().animate_bool_responsive(resp.id.with("sw"), *value);
    if has_desc {
        ui.painter().text(
            pos2(rect.left(), rect.center().y - 8.5),
            Align2::LEFT_CENTER,
            label,
            font_med(13.5),
            pal.text,
        );
        ui.painter().text(
            pos2(rect.left(), rect.center().y + 9.5),
            Align2::LEFT_CENTER,
            desc,
            font_reg(11.5),
            pal.text_2,
        );
    } else {
        ui.painter().text(
            pos2(rect.left(), rect.center().y),
            Align2::LEFT_CENTER,
            label,
            font_med(13.0),
            pal.text,
        );
    }
    let sw_w = 40.0;
    let sw_h = 22.0;
    let sw_rect = Rect::from_center_size(
        pos2(rect.right() - sw_w * 0.5, rect.center().y),
        vec2(sw_w, sw_h),
    );
    let track_col = mix(mix(pal.surface, pal.text, 0.14), pal.accent, t);
    ui.painter()
        .rect_filled(sw_rect, CornerRadius::same(11), track_col);
    let knob_x = sw_rect.left() + 11.0 + t * (sw_w - 22.0);
    let knob_col = Color32::WHITE;
    ui.painter()
        .circle_filled(pos2(knob_x, sw_rect.center().y), 8.2, knob_col);
    changed
}

/// Custom matte horizontal slider (zero default egui chrome).
pub fn styled_slider(
    ui: &mut Ui,
    width: f32,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    pal: &SkinPalette,
) -> bool {
    let (min_v, max_v) = (*range.start(), *range.end());
    let span = (max_v - min_v).max(1e-6);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    if hovered || dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut changed = false;
    if (dragging || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let frac = ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        *value = min_v + frac * span;
        changed = true;
    }
    let frac = ((*value - min_v) / span).clamp(0.0, 1.0);
    let cy = rect.center().y;
    let th = if hovered || dragging { 5.0 } else { 4.0 };
    let track = Rect::from_min_max(pos2(rect.left(), cy - th * 0.5), pos2(rect.right(), cy + th * 0.5));
    ui.painter()
        .rect_filled(track, CornerRadius::same(3), pal.track);
    let fx = rect.left() + rect.width() * frac;
    ui.painter().rect_filled(
        Rect::from_min_max(track.left_top(), pos2(fx, track.bottom())),
        CornerRadius::same(3),
        pal.accent,
    );
    let kr = if hovered || dragging { 7.5 } else { 6.0 };
    ui.painter().circle_filled(pos2(fx, cy), kr, pal.thumb);
    changed
}

/// Custom vertical EQ fader with center 0 dB line and glowing accent bar.
pub fn eq_fader(ui: &mut Ui, width: f32, height: f32, value_db: &mut f32, pal: &SkinPalette, enabled: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    if hovered || dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let mut changed = false;
    let pad = 8.0;
    let usable_h = (rect.height() - pad * 2.0).max(1.0);
    let top_y = rect.top() + pad;
    let bot_y = rect.bottom() - pad;
    if (dragging || resp.clicked())
        && let Some(p) = resp.interact_pointer_pos()
    {
        let frac = 1.0 - ((p.y - top_y) / usable_h).clamp(0.0, 1.0);
        *value_db = -12.0 + frac * 24.0;
        changed = true;
    }

    let cx = rect.center().x;
    let zero_y = top_y + usable_h * 0.5;
    let frac = ((*value_db + 12.0) / 24.0).clamp(0.0, 1.0);
    let knob_y = bot_y - frac * usable_h;

    // 0 dB tick
    ui.painter().line_segment(
        [pos2(cx - 8.0, zero_y), pos2(cx + 8.0, zero_y)],
        Stroke::new(1.0, mix(pal.surface, pal.text, 0.14)),
    );
    // Rail
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(cx - 2.0, top_y), pos2(cx + 2.0, bot_y)),
        CornerRadius::same(2),
        pal.track,
    );
    // Active bar from 0 dB to knob
    let (y0, y1) = if knob_y < zero_y {
        (knob_y, zero_y)
    } else {
        (zero_y, knob_y)
    };
    let bar_col = if enabled {
        pal.accent
    } else {
        mix(pal.surface, pal.text, 0.30)
    };
    ui.painter().rect_filled(
        Rect::from_min_max(pos2(cx - 2.5, y0), pos2(cx + 2.5, y1)),
        CornerRadius::same(2),
        bar_col,
    );
    let kr = if hovered || dragging { 6.5 } else { 5.0 };
    ui.painter().circle_filled(pos2(cx, knob_y), kr, pal.thumb);
    changed
}

pub fn draw_cover(
    ui: &mut Ui,
    size: f32,
    rounding: u8,
    texture: Option<&TextureHandle>,
    pal: &SkinPalette,
    level: f32,
    glow_color: Option<Color32>,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());

    // Only show ambient halo when a real accent/cover color is active
    if let Some(gc) = glow_color {
        paint_radial_glow(
            ui.painter(),
            rect.center() + vec2(0.0, 8.0),
            size * 0.68,
            gc,
            if pal.dark { 0.16 } else { 0.10 },
        );
    }
    // Crisp dark drop shadow
    ui.painter().rect_filled(
        rect.translate(vec2(0.0, 8.0)).shrink(6.0),
        CornerRadius::same(rounding),
        with_alpha(Color32::BLACK, if pal.dark { 0.36 } else { 0.12 }),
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
            Stroke::new(1.0, with_alpha(Color32::WHITE, if pal.dark { 0.08 } else { 0.06 })),
            StrokeKind::Inside,
        );
    } else {
        let ph_bg = mix(pal.surface, pal.text, 0.045);
        ui.painter()
            .rect_filled(rect, CornerRadius::same(rounding), ph_bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(rounding),
            Stroke::new(1.0, pal.stroke),
            StrokeKind::Inside,
        );
        let wave_col = mix(ph_bg, pal.text, 0.68);
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size * 0.52));
        draw_logo_wave(
            ui.painter(),
            icon_rect,
            wave_col,
            level,
            (size * 0.028).clamp(3.0, 7.5),
        );
    }
    rect
}

/// Aspect-fill full-bleed background artwork (used by SoundCloudSkin).
pub fn draw_cover_bleed(painter: &Painter, rect: Rect, texture: Option<&TextureHandle>, pal: &SkinPalette) {
    if let Some(tex) = texture {
        let img_size = tex.size_vec2();
        let rect_aspect = rect.width() / rect.height().max(1.0);
        let img_aspect = img_size.x / img_size.y.max(1.0);
        let uv = if img_aspect > rect_aspect {
            let keep = rect_aspect / img_aspect;
            let pad = (1.0 - keep) * 0.5;
            Rect::from_min_max(pos2(pad, 0.0), pos2(1.0 - pad, 1.0))
        } else {
            let keep = img_aspect / rect_aspect;
            let pad = (1.0 - keep) * 0.5;
            Rect::from_min_max(pos2(0.0, pad), pos2(1.0, 1.0 - pad))
        };
        let mut mesh = Mesh::with_texture(tex.id());
        mesh.add_rect_with_uv(rect, uv, Color32::WHITE);
        painter.add(Shape::mesh(mesh));
    } else {
        painter.rect_filled(rect, CornerRadius::ZERO, pal.placeholder);
        let icon_sz = rect.width().min(rect.height()) * 0.42;
        let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.center().y - 40.0), Vec2::splat(icon_sz));
        draw_logo_wave(painter, icon_rect, mix(pal.placeholder, pal.text, 0.16), 0.0, (icon_sz * 0.04).clamp(4.0, 9.0));
    }
}

pub fn circle_icon_button(
    ui: &mut Ui,
    kind: IconKind,
    diameter: f32,
    icon_size: f32,
    bg: Color32,
    fg: Color32,
    tooltip: &str,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click());
    let hov_t = ui.ctx().animate_bool_responsive(resp.id.with("ch"), resp.hovered());
    let dn_t = ui.ctx().animate_bool_responsive(resp.id.with("cd"), resp.is_pointer_button_down_on());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let rad = diameter * 0.5 * (1.0 + hov_t * 0.04 - dn_t * 0.07);
    ui.painter().circle_filled(rect.center(), rad, bg);
    draw_icon(ui.painter(), rect.center(), icon_size, kind, fg);
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

pub fn seekbar(
    ui: &mut Ui,
    width: f32,
    progress: f32,
    duration_sec: f64,
    pal: &SkinPalette,
) -> Option<f32> {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 24.0), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    let hot_t = ui
        .ctx()
        .animate_bool_responsive(resp.id.with("sb_h"), hovered || dragging);
    if hovered || dragging {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let pointer_frac = resp
        .interact_pointer_pos()
        .map(|p| ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0));
    let target_frac = if dragging || resp.clicked() {
        pointer_frac
    } else {
        None
    };

    let display_frac = if dragging {
        pointer_frac.unwrap_or(progress)
    } else {
        progress
    }
    .clamp(0.0, 1.0);

    let track_h = 2.8 + hot_t * 2.0;
    let cy = rect.center().y;
    let track_rect = Rect::from_min_max(
        pos2(rect.left(), cy - track_h * 0.5),
        pos2(rect.right(), cy + track_h * 0.5),
    );
    ui.painter()
        .rect_filled(track_rect, CornerRadius::same(4), pal.track);

    let fill_x = rect.left() + rect.width() * display_frac;
    ui.painter().rect_filled(
        Rect::from_min_max(track_rect.left_top(), pos2(fill_x, track_rect.bottom())),
        CornerRadius::same(4),
        pal.fill,
    );

    let thumb_r = 5.2 + hot_t * 1.8;
    ui.painter()
        .circle_filled(pos2(fill_x, cy), thumb_r, pal.thumb);

    if hovered
        && duration_sec > 0.0
        && let Some(hp) = resp.hover_pos()
    {
        let f = ((hp.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let tip = format_time(duration_sec * f as f64);
        ui.painter().text(
            pos2(hp.x, rect.top() - 4.0),
            Align2::CENTER_BOTTOM,
            tip,
            font_mono(10.5),
            pal.text_2,
        );
    }

    target_frac
}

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

    let pointer_frac = resp
        .interact_pointer_pos()
        .map(|p| ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0));
    let target_frac = if dragging || resp.clicked() {
        pointer_frac
    } else {
        None
    };

    let display_frac = if dragging {
        pointer_frac.unwrap_or(progress)
    } else {
        progress
    }
    .clamp(0.0, 1.0);
    let hover_frac = resp
        .hover_pos()
        .map(|p| ((p.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0));

    let bars = if peaks.is_empty() { 76 } else { peaks.len() };
    let gap = 2.0f32;
    let bar_w = ((rect.width() - gap * (bars.saturating_sub(1)) as f32) / bars as f32).max(1.5);
    let baseline = rect.top() + rect.height() * 0.68;
    let top_max = rect.height() * 0.60;
    let bot_max = rect.height() * 0.24;

    for i in 0..bars {
        let frac = (i as f32 + 0.5) / bars as f32;
        let base_amp = if peaks.is_empty() {
            let x = i as f32 * 0.41;
            0.20 + 0.46 * (x.sin().abs() * 0.62 + (x * 0.33).cos().abs() * 0.38)
        } else {
            peaks[i]
        };
        let boost = if (frac - display_frac).abs() < 0.025 {
            1.0 + live_level * 0.18
        } else {
            1.0
        };
        let amp = (base_amp * boost).clamp(0.08, 1.0);

        let x = rect.left() + i as f32 * (bar_w + gap);
        let played = frac <= display_frac;
        let preview = hover_frac
            .map(|hf| hf > display_frac && frac > display_frac && frac <= hf)
            .unwrap_or(false);

        let col_top = if played {
            pal.fill
        } else if preview {
            mix(pal.fill, mix(pal.surface, pal.text, 0.28), 0.5)
        } else {
            mix(pal.surface, pal.text, 0.18)
        };
        let col_bot = mix(pal.surface, col_top, if played { 0.45 } else { 0.35 });

        ui.painter().rect_filled(
            Rect::from_min_max(pos2(x, baseline - amp * top_max), pos2(x + bar_w, baseline - 0.5)),
            CornerRadius::same(1),
            col_top,
        );
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(x, baseline + 1.0),
                pos2(x + bar_w, baseline + 1.0 + amp * bot_max),
            ),
            CornerRadius::same(1),
            col_bot,
        );
    }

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
            font_mono(10.5),
            pal.text_2,
        );
    }

    target_frac
}

pub fn volume_slider(ui: &mut Ui, width: f32, value: f32, pal: &SkinPalette) -> Option<f32> {
    let mut v = value;
    if styled_slider(ui, width, &mut v, 0.0..=1.0, pal) {
        Some(v)
    } else {
        None
    }
}
