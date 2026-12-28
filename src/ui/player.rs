use crate::model::{AppView, RepeatMode, SkinStyle, Track, format_time};
use crate::theme::{SkinPalette, mix, with_alpha};
use crate::ui::widgets::{
    IconKind, circle_icon_button, draw_cover, draw_cover_bleed, draw_icon, font_bold, font_med,
    font_mono, font_reg, icon_button, play_circle_button, seekbar, waveform_seekbar,
};
use egui::{
    Align2, Color32, CornerRadius, Mesh, Sense, Shape, Stroke, StrokeKind, TextureHandle, Ui,
    Vec2, pos2, vec2,
};

pub struct PlayerViewState<'a> {
    pub track: Option<&'a Track>,
    pub cover: Option<&'a TextureHandle>,
    pub glow_color: Option<Color32>,
    pub playing: bool,
    pub position_sec: f64,
    pub duration_sec: f64,
    pub volume: f32,
    pub muted: bool,
    pub speed: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub favorite: bool,
    pub eq_enabled: bool,
    pub skin: SkinStyle,
    pub waveform: &'a [f32],
    pub waveform_enabled: bool,
    pub show_tech_badge: bool,
    pub live_level: f32,
}

#[derive(Default)]
pub struct PlayerActions {
    pub toggle_play: bool,
    pub prev: bool,
    pub next: bool,
    pub seek_frac: Option<f32>,
    pub set_volume: Option<f32>,
    pub toggle_mute: bool,
    pub toggle_shuffle: bool,
    pub cycle_repeat: bool,
    pub toggle_favorite: bool,
    pub add_folder: bool,
    pub open_view: Option<AppView>,
}

pub fn render_player(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    match st.skin {
        SkinStyle::Spotify => render_spotify(ui, pal, st),
        SkinStyle::Yandex => render_yandex(ui, pal, st),
        SkinStyle::SoundCloud => render_soundcloud(ui, pal, st),
    }
}

fn track_texts<'a>(st: &'a PlayerViewState<'a>) -> (&'a str, &'a str) {
    match st.track {
        Some(t) => (t.display_title(), t.display_artist()),
        None => ("Ничего не играет", "Нажми поиск или перетащи файлы"),
    }
}

fn track_dur_prog(st: &PlayerViewState<'_>) -> (f64, f32) {
    let dur = if st.duration_sec > 0.0 {
        st.duration_sec
    } else {
        st.track.map(|t| t.duration_sec as f64).unwrap_or(0.0)
    };
    let prog = if dur > 0.0 {
        (st.position_sec / dur).clamp(0.0, 1.0) as f32
    } else {
        0.0
    };
    (dur, prog)
}

/// Faithful port of `SpotifySkin` from player_skins.plugin.
fn render_spotify(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    let mut act = PlayerActions::default();
    let full = ui.max_rect();
    let cw = full.width().clamp(300.0, 480.0);
    let cl = full.center().x - cw * 0.5;
    let mid = cl + cw * 0.5;

    // Header: chevron_down | caption + source | more_v
    let hc = full.top() + 34.0;
    let mut l_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + 32.0, hc), vec2(40.0, 40.0))),
    );
    if icon_button(&mut l_ui, IconKind::ChevronDown, 40.0, 22.0, pal.icon, pal.pill_on, "Поиск и медиатека (Ctrl+F)").clicked() {
        act.open_view = Some(AppView::Search);
    }

    ui.painter().text(
        pos2(mid, hc - 7.0),
        Align2::CENTER_CENTER,
        "ИГРАЕТ ИЗ МЕДИАТЕКИ",
        font_med(10.0),
        pal.text_2,
    );
    let source = st
        .track
        .map(|t| if t.album.is_empty() { "AIzbik" } else { t.album.as_str() })
        .unwrap_or("AIzbik");
    ui.painter().text(
        pos2(mid, hc + 8.0),
        Align2::CENTER_CENTER,
        truncate_str(source, 30),
        font_bold(12.5),
        pal.text,
    );

    let mut r_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 32.0, hc), vec2(40.0, 40.0))),
    );
    if icon_button(&mut r_ui, IconKind::MoreV, 40.0, 20.0, pal.icon, pal.pill_on, "Настройки, темы и EQ").clicked() {
        act.open_view = Some(AppView::Settings);
    }

    // Bottom peek lyrics card (signature Spotify bottom card!)
    let lcard_h = 46.0;
    let lcard_rect = egui::Rect::from_min_size(
        pos2(cl + 16.0, full.bottom() - lcard_h + 10.0),
        vec2(cw - 32.0, lcard_h + 8.0),
    );
    let lcard_resp = ui.interact(lcard_rect, ui.id().with("sp_lcard"), Sense::click());
    if lcard_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let lcard_col = if lcard_resp.hovered() {
        mix(pal.card, Color32::WHITE, 0.08)
    } else {
        pal.card
    };
    ui.painter()
        .rect_filled(lcard_rect, CornerRadius::same(16), lcard_col);
    ui.painter().text(
        pos2(lcard_rect.left() + 18.0, lcard_rect.top() + 20.0),
        Align2::LEFT_CENTER,
        "Текст песни",
        font_bold(13.5),
        pal.text,
    );
    draw_icon(
        ui.painter(),
        pos2(lcard_rect.right() - 24.0, lcard_rect.top() + 20.0),
        14.0,
        IconKind::ChevronUp,
        pal.text_2,
    );
    if lcard_resp.clicked() {
        act.open_view = Some(AppView::Lyrics);
    }

    // Utility row: search (left) | playlists, queue (right)
    let row_y = full.bottom() - 72.0;
    let mut dev_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + 34.0, row_y), vec2(40.0, 40.0))),
    );
    if icon_button(&mut dev_ui, IconKind::Search, 36.0, 18.0, pal.icon_dim, pal.pill_on, "Поиск (Ctrl+F)").clicked() {
        act.open_view = Some(AppView::Search);
    }

    let mut q_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 34.0, row_y), vec2(40.0, 40.0))),
    );
    if icon_button(&mut q_ui, IconKind::QueueList, 36.0, 18.0, pal.icon_dim, pal.pill_on, "Очередь (Q)").clicked() {
        act.open_view = Some(AppView::Queue);
    }
    let mut pl_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 82.0, row_y), vec2(40.0, 40.0))),
    );
    if icon_button(&mut pl_ui, IconKind::ListBullets, 36.0, 18.0, pal.icon_dim, pal.pill_on, "Плейлисты").clicked() {
        act.open_view = Some(AppView::Playlists);
    }

    // Transport row: shuffle, prev, PLAY (white circle 64), next, repeat
    let tr_y = full.bottom() - 140.0;
    let outer = cw * 0.5 - 38.0;
    let inner = outer * 0.51;
    let mut sh_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid - outer, tr_y), vec2(40.0, 40.0))),
    );
    let sh_resp = icon_button(&mut sh_ui, IconKind::Shuffle, 38.0, 20.0, if st.shuffle { pal.accent } else { pal.icon }, pal.pill_on, "Перемешать (S)");
    if st.shuffle {
        ui.painter().circle_filled(pos2(mid - outer, tr_y + 20.0), 2.2, pal.accent);
    }
    if sh_resp.clicked() {
        act.toggle_shuffle = true;
    }

    let mut pr_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid - inner, tr_y), vec2(48.0, 48.0))),
    );
    if icon_button(&mut pr_ui, IconKind::Prev, 46.0, 26.0, pal.icon, pal.pill_on, "Предыдущий (←)").clicked() {
        act.prev = true;
    }

    let mut play_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid, tr_y), vec2(68.0, 68.0))),
    );
    if play_circle_button(&mut play_ui, st.playing, 64.0, pal.play_bg, pal.play_icon)
        .on_hover_text("Пауза / Воспр. (Space)")
        .clicked()
    {
        act.toggle_play = true;
    }

    let mut nx_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid + inner, tr_y), vec2(48.0, 48.0))),
    );
    if icon_button(&mut nx_ui, IconKind::Next, 46.0, 26.0, pal.icon, pal.pill_on, "Следующий (→)").clicked() {
        act.next = true;
    }

    let mut rp_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid + outer, tr_y), vec2(40.0, 40.0))),
    );
    let (rk, rc) = match st.repeat {
        RepeatMode::Off => (IconKind::Repeat, pal.icon),
        RepeatMode::All => (IconKind::Repeat, pal.accent),
        RepeatMode::One => (IconKind::RepeatOne, pal.accent),
    };
    let rp_resp = icon_button(&mut rp_ui, rk, 38.0, 20.0, rc, pal.pill_on, "Повтор (R)");
    if !matches!(st.repeat, RepeatMode::Off) {
        ui.painter().circle_filled(pos2(mid + outer, tr_y + 20.0), 2.2, pal.accent);
    }
    if rp_resp.clicked() {
        act.cycle_repeat = true;
    }

    // Seekbar + timestamps (authentic Spotify line seekbar)
    let (dur, prog) = track_dur_prog(st);
    let sy = full.bottom() - 210.0;
    let seek_w = cw - 48.0;
    let mut sb_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(pos2(cl + 24.0, sy - 12.0), vec2(seek_w, 24.0))),
    );
    if let Some(f) = seekbar(&mut sb_ui, seek_w, prog, dur, pal) {
        act.seek_frac = Some(f);
    }
    ui.painter().text(
        pos2(cl + 24.0, sy + 18.0),
        Align2::LEFT_CENTER,
        format_time(st.position_sec),
        font_mono(11.0),
        pal.text_2,
    );
    ui.painter().text(
        pos2(cl + cw - 24.0, sy + 18.0),
        Align2::RIGHT_CENTER,
        format_time(dur),
        font_mono(11.0),
        pal.text_2,
    );

    // Title + Artist + plus_circle / check_circle (exact Spotify signature!)
    let rc_y = full.bottom() - 260.0;
    let (title, artist) = track_texts(st);
    let text_right = cl + cw - 68.0;
    ui.painter().text(
        pos2(cl + 24.0, rc_y - 10.0),
        Align2::LEFT_CENTER,
        truncate_str(title, ((text_right - (cl + 24.0)) / 9.5).max(12.0) as usize),
        font_bold(20.0),
        pal.text,
    );
    ui.painter().text(
        pos2(cl + 24.0, rc_y + 13.0),
        Align2::LEFT_CENTER,
        truncate_str(artist, ((text_right - (cl + 24.0)) / 7.5).max(16.0) as usize),
        font_reg(14.5),
        pal.text_2,
    );

    let mut lk_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 40.0, rc_y), vec2(44.0, 44.0))),
    );
    if st.track.is_some() {
        let (kind, col) = if st.favorite {
            (IconKind::CheckCircle, pal.accent)
        } else {
            (IconKind::PlusCircle, pal.icon)
        };
        if icon_button(&mut lk_ui, kind, 40.0, 26.0, col, pal.pill_on, "В избранное").clicked() {
            act.toggle_favorite = true;
        }
    } else if icon_button(&mut lk_ui, IconKind::FolderPlus, 40.0, 22.0, pal.accent, pal.pill_on, "Добавить папку").clicked() {
        act.add_folder = true;
    }

    // Cover art centered between header and title row (rounding: 7.5)
    let cov_top = full.top() + 72.0;
    let cov_bot = rc_y - 36.0;
    let cov_size = (cov_bot - cov_top).min(cw - 48.0).clamp(140.0, 380.0);
    let cov_rect = egui::Rect::from_center_size(
        pos2(mid, cov_top + (cov_bot - cov_top) * 0.5),
        Vec2::splat(cov_size),
    );
    let mut cov_ui = ui.new_child(egui::UiBuilder::new().max_rect(cov_rect));
    draw_cover(&mut cov_ui, cov_size, 8, st.cover, pal, st.live_level, st.glow_color);

    act
}

/// Faithful port of `YandexSkin` from player_skins.plugin.
fn render_yandex(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    let mut act = PlayerActions::default();
    let full = ui.max_rect();
    let cw = full.width().clamp(300.0, 480.0);
    let cl = full.center().x - cw * 0.5;
    let mid = cl + cw * 0.5;

    // Header: chevron_down | source | search, list_bullets
    let hc = full.top() + 32.0;
    let mut l_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + 30.0, hc), vec2(40.0, 40.0))),
    );
    if icon_button(&mut l_ui, IconKind::ChevronDown, 38.0, 22.0, pal.icon_dim, pal.pill_on, "Поиск и медиатека (Ctrl+F)").clicked() {
        act.open_view = Some(AppView::Search);
    }

    let source = st
        .track
        .map(|t| if t.album.is_empty() { "AIzbik" } else { t.album.as_str() })
        .unwrap_or("AIzbik");
    ui.painter().text(
        pos2(mid, hc),
        Align2::CENTER_CENTER,
        truncate_str(source, 26),
        font_med(13.5),
        pal.text,
    );

    let mut s_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 72.0, hc), vec2(40.0, 40.0))),
    );
    if icon_button(&mut s_ui, IconKind::Search, 36.0, 18.0, pal.icon_dim, pal.pill_on, "Поиск (Ctrl+F)").clicked() {
        act.open_view = Some(AppView::Search);
    }
    let mut q_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 28.0, hc), vec2(40.0, 40.0))),
    );
    if icon_button(&mut q_ui, IconKind::ListBullets, 36.0, 20.0, pal.icon_dim, pal.pill_on, "Очередь (Q)").clicked() {
        act.open_view = Some(AppView::Queue);
    }

    // Bottom signature Vibe card with exact cubic swoosh waves from player_skins.plugin
    let vibe_rect = egui::Rect::from_min_size(
        pos2(cl + 24.0, full.bottom() - 78.0),
        vec2(cw - 48.0, 52.0),
    );
    let vibe_resp = ui.interact(vibe_rect, ui.id().with("ya_vibe"), Sense::click());
    if vibe_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let vibe_bg = if vibe_resp.hovered() { pal.pill_on } else { pal.card };
    ui.painter()
        .rect_filled(vibe_rect, CornerRadius::same(16), vibe_bg);
    ui.painter().rect_stroke(
        vibe_rect,
        CornerRadius::same(16),
        Stroke::new(1.0, pal.stroke),
        StrokeKind::Inside,
    );
    // Exact swoosh cubic wave curves clipped to vibe_rect
    let vp = ui.painter().with_clip_rect(vibe_rect);
    let vw = vibe_rect.width();
    let vh = vibe_rect.height();
    let vl = vibe_rect.left();
    let vt = vibe_rect.top();
    let curves: [(f32, f32, f32, f32, f32, f32, f32, f32, f32, f32); 4] = [
        (-0.02, 0.95, 0.10, 0.10, 0.20, 1.10, 0.34, 0.45, 1.6, 0.34),
        (0.00, 0.62, 0.12, 0.30, 0.22, 0.95, 0.30, 0.70, 1.0, 0.16),
        (0.66, 0.88, 0.78, 0.20, 0.88, 0.95, 1.02, 0.30, 1.6, 0.34),
        (0.72, 0.62, 0.82, 0.38, 0.92, 0.80, 1.02, 0.55, 1.0, 0.16),
    ];
    let swoosh_col = if pal.dark { Color32::WHITE } else { Color32::BLACK };
    for (x0, y0, c1x, c1y, c2x, c2y, x1, y1, sw, al) in curves {
        let mut pts = Vec::with_capacity(20);
        let p0 = pos2(vl + x0 * vw, vt + y0 * vh);
        let p1 = pos2(vl + c1x * vw, vt + c1y * vh);
        let p2 = pos2(vl + c2x * vw, vt + c2y * vh);
        let p3 = pos2(vl + x1 * vw, vt + y1 * vh);
        for i in 0..=18 {
            let t = i as f32 / 18.0;
            let u = 1.0 - t;
            let x = u * u * u * p0.x + 3.0 * u * u * t * p1.x + 3.0 * u * t * t * p2.x + t * t * t * p3.x;
            let y = u * u * u * p0.y + 3.0 * u * u * t * p1.y + 3.0 * u * t * t * p2.y + t * t * t * p3.y;
            pts.push(pos2(x, y));
        }
        vp.add(Shape::line(pts, Stroke::new(sw, mix(vibe_bg, swoosh_col, al))));
    }
    ui.painter().text(
        vibe_rect.center() + vec2(0.0, -7.0),
        Align2::CENTER_CENTER,
        "Моя волна · Плейлисты",
        font_bold(13.5),
        pal.text,
    );
    ui.painter().text(
        vibe_rect.center() + vec2(0.0, 10.0),
        Align2::CENTER_CENTER,
        "Открыть подборки и треки",
        font_reg(11.0),
        pal.text_2,
    );
    if vibe_resp.clicked() {
        act.open_view = Some(AppView::Playlists);
    }

    // Bottom peek strip edge (signature Yandex stacked cards hint)
    let peek_rect = egui::Rect::from_min_size(
        pos2(cl + 24.0, full.bottom() - 14.0),
        vec2(cw - 48.0, 20.0),
    );
    ui.painter().rect_filled(
        peek_rect,
        CornerRadius::same(12),
        mix(pal.bg, if pal.dark { Color32::WHITE } else { Color32::BLACK }, 0.045),
    );

    // Signature 3 capsule pill buttons (72x48): repeat | lyrics_y | search
    let pills_y = full.bottom() - 134.0;
    let pill_w = ((cw - 84.0) / 3.0).clamp(72.0, 104.0);
    let pill_h = 48.0;
    let pill_xs = [cl + 28.0 + pill_w * 0.5, mid, cl + cw - 28.0 - pill_w * 0.5];
    let rep_on = !matches!(st.repeat, RepeatMode::Off);
    let pill_defs = [
        (
            pill_xs[0],
            match st.repeat {
                RepeatMode::One => IconKind::RepeatOne,
                _ => IconKind::Repeat,
            },
            rep_on,
            "Повтор (R)",
            0,
        ),
        (pill_xs[1], IconKind::LyricsY, false, "Текст песни (L)", 1),
        (pill_xs[2], IconKind::Search, false, "Поиск и медиатека (Ctrl+F)", 2),
    ];
    for (cx, icon, active, tip, id) in pill_defs {
        let r = egui::Rect::from_center_size(pos2(cx, pills_y), vec2(pill_w, pill_h));
        let resp = ui.interact(r, ui.id().with(("ya_pill", id)), Sense::click());
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let bg = if active || resp.hovered() { pal.pill_on } else { pal.pill };
        ui.painter().rect_filled(r, CornerRadius::same(24), bg);
        draw_icon(
            ui.painter(),
            r.center(),
            21.0,
            icon,
            if active { pal.text } else { pal.icon_dim },
        );
        if resp.on_hover_text(tip).clicked() {
            match id {
                0 => act.cycle_repeat = true,
                1 => act.open_view = Some(AppView::Lyrics),
                _ => act.open_view = Some(AppView::Search),
            }
        }
    }

    // Transport row: heart_off | prev | YELLOW PLAY (64) | next | heart
    let tr_y = full.bottom() - 220.0;
    let mut dis_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + 44.0, tr_y), vec2(44.0, 44.0))),
    );
    if icon_button(&mut dis_ui, IconKind::HeartOff, 40.0, 22.0, pal.icon_dim, pal.pill_on, "Пропустить").clicked() {
        act.next = true;
    }

    let mut pr_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid - 74.0, tr_y), vec2(48.0, 48.0))),
    );
    if icon_button(&mut pr_ui, IconKind::Prev, 46.0, 26.0, pal.icon, pal.pill_on, "Предыдущий (←)").clicked() {
        act.prev = true;
    }

    let mut play_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid, tr_y), vec2(68.0, 68.0))),
    );
    if play_circle_button(&mut play_ui, st.playing, 64.0, pal.play_bg, pal.play_icon)
        .on_hover_text("Пауза / Воспр. (Space)")
        .clicked()
    {
        act.toggle_play = true;
    }

    let mut nx_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid + 74.0, tr_y), vec2(48.0, 48.0))),
    );
    if icon_button(&mut nx_ui, IconKind::Next, 46.0, 26.0, pal.icon, pal.pill_on, "Следующий (→)").clicked() {
        act.next = true;
    }

    let mut lk_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 44.0, tr_y), vec2(44.0, 44.0))),
    );
    let (lk_kind, lk_col) = if st.favorite {
        (IconKind::HeartFilled, pal.text)
    } else {
        (IconKind::Heart, pal.icon_dim)
    };
    if icon_button(&mut lk_ui, lk_kind, 40.0, 22.0, lk_col, pal.pill_on, "Избранное").clicked() {
        act.toggle_favorite = true;
    }

    // Thin authentic Yandex seekbar + timestamps
    let (dur, prog) = track_dur_prog(st);
    let sy = full.bottom() - 282.0;
    let seek_w = cw - 56.0;
    let mut sb_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(pos2(cl + 28.0, sy - 12.0), vec2(seek_w, 24.0))),
    );
    if let Some(f) = seekbar(&mut sb_ui, seek_w, prog, dur, pal) {
        act.seek_frac = Some(f);
    }
    ui.painter().text(
        pos2(cl + 28.0, sy + 16.0),
        Align2::LEFT_CENTER,
        format_time(st.position_sec),
        font_mono(11.5),
        pal.text_2,
    );
    ui.painter().text(
        pos2(cl + cw - 28.0, sy + 16.0),
        Align2::RIGHT_CENTER,
        format_time(dur),
        font_mono(11.5),
        pal.text_2,
    );

    // Signature Yandex title row: circular 50x50 artist avatar + title/artist + more_v
    let row_y = full.bottom() - 334.0;
    let av_center = pos2(cl + 54.0, row_y);
    if let Some(tex) = st.cover {
        let av_rect = egui::Rect::from_center_size(av_center, Vec2::splat(48.0));
        egui::Image::from_texture((tex.id(), av_rect.size()))
            .corner_radius(CornerRadius::same(24))
            .paint_at(ui, av_rect);
    } else {
        ui.painter().circle_filled(av_center, 24.0, pal.pill_on);
        ui.painter().circle_stroke(av_center, 24.0, Stroke::new(1.0, pal.stroke));
        let initial = st
            .track
            .and_then(|t| t.display_artist().chars().next())
            .unwrap_or('♪');
        ui.painter().text(
            av_center,
            Align2::CENTER_CENTER,
            initial.to_uppercase().to_string(),
            font_bold(18.0),
            pal.text_2,
        );
    }

    let (title, artist) = track_texts(st);
    let tx = cl + 90.0;
    let right_limit = cl + cw - 68.0;
    ui.painter().text(
        pos2(tx, row_y - 9.0),
        Align2::LEFT_CENTER,
        truncate_str(title, ((right_limit - tx) / 9.2).max(10.0) as usize),
        font_bold(18.5),
        pal.text,
    );
    ui.painter().text(
        pos2(tx, row_y + 11.0),
        Align2::LEFT_CENTER,
        truncate_str(artist, ((right_limit - tx) / 7.5).max(12.0) as usize),
        font_reg(14.0),
        pal.text_2,
    );

    let mut mr_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cl + cw - 40.0, row_y), vec2(40.0, 40.0))),
    );
    if icon_button(&mut mr_ui, IconKind::MoreV, 38.0, 20.0, pal.icon_dim, pal.pill_on, "Настройки, темы и EQ").clicked() {
        act.open_view = Some(AppView::Settings);
    }

    // Soft-rounded cover art (rounding: 12)
    let cov_top = full.top() + 64.0;
    let cov_bot = row_y - 40.0;
    let cov_size = (cov_bot - cov_top).min(cw - 56.0).clamp(130.0, 360.0);
    let cov_rect = egui::Rect::from_center_size(
        pos2(mid, cov_top + (cov_bot - cov_top) * 0.5),
        Vec2::splat(cov_size),
    );
    let mut cov_ui = ui.new_child(egui::UiBuilder::new().max_rect(cov_rect));
    draw_cover(&mut cov_ui, cov_size, 14, st.cover, pal, st.live_level, st.glow_color);

    act
}

/// Faithful port of `SoundCloudSkin` from player_skins.plugin:
/// Full-bleed cover art, black-boxed title/artist top-left, white action circles top-right,
/// floating translucent transport, edge-to-edge orange waveform, black time pill,
/// neat search bar above bottom 5-icon bar.
fn render_soundcloud(ui: &mut Ui, pal: &SkinPalette, st: &PlayerViewState<'_>) -> PlayerActions {
    let mut act = PlayerActions::default();
    let full = ui.max_rect();
    let bar_h = 62.0;
    let art_rect = egui::Rect::from_min_max(full.left_top(), pos2(full.right(), full.bottom() - bar_h));

    // Full-bleed background artwork
    draw_cover_bleed(ui.painter(), art_rect, st.cover, pal);

    // Subtle dark gradient scrims for crisp readability over any cover
    let mut top_scrim = Mesh::default();
    top_scrim.colored_vertex(art_rect.left_top(), with_alpha(Color32::BLACK, 0.45));
    top_scrim.colored_vertex(art_rect.right_top(), with_alpha(Color32::BLACK, 0.45));
    top_scrim.colored_vertex(pos2(art_rect.right(), art_rect.top() + 180.0), Color32::TRANSPARENT);
    top_scrim.colored_vertex(pos2(art_rect.left(), art_rect.top() + 180.0), Color32::TRANSPARENT);
    top_scrim.add_triangle(0, 1, 2);
    top_scrim.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(top_scrim));

    let scrim_y = art_rect.bottom() - 260.0;
    let mut bot_scrim = Mesh::default();
    bot_scrim.colored_vertex(pos2(art_rect.left(), scrim_y), Color32::TRANSPARENT);
    bot_scrim.colored_vertex(pos2(art_rect.right(), scrim_y), Color32::TRANSPARENT);
    bot_scrim.colored_vertex(art_rect.right_bottom(), with_alpha(Color32::BLACK, 0.78));
    bot_scrim.colored_vertex(art_rect.left_bottom(), with_alpha(Color32::BLACK, 0.78));
    bot_scrim.add_triangle(0, 1, 2);
    bot_scrim.add_triangle(0, 2, 3);
    ui.painter().add(Shape::mesh(bot_scrim));

    // Solid bottom bar
    let bot_bar = egui::Rect::from_min_max(pos2(full.left(), art_rect.bottom()), full.right_bottom());
    ui.painter().rect_filled(bot_bar, CornerRadius::ZERO, Color32::from_rgb(0x12, 0x12, 0x12));

    // Top-left signature BLACK boxed title + artist tags
    let (title, artist) = track_texts(st);
    let max_tag_w = (full.width() - 92.0).max(120.0);
    let t_font = font_bold(16.0);
    let t_str = truncate_str(title, (max_tag_w / 9.2).max(12.0) as usize);
    let t_galley = ui.painter().layout_no_wrap(t_str.clone(), t_font.clone(), Color32::WHITE);
    let t_rect = egui::Rect::from_min_size(
        pos2(full.left() + 18.0, full.top() + 28.0),
        vec2((t_galley.size().x + 18.0).min(max_tag_w), 28.0),
    );
    ui.painter().rect_filled(t_rect, CornerRadius::same(2), Color32::BLACK);
    ui.painter().text(
        pos2(t_rect.left() + 9.0, t_rect.center().y),
        Align2::LEFT_CENTER,
        t_str,
        t_font,
        Color32::WHITE,
    );

    let a_font = font_reg(14.5);
    let a_str = truncate_str(artist, (max_tag_w / 8.0).max(14.0) as usize);
    let a_galley = ui.painter().layout_no_wrap(a_str.clone(), a_font.clone(), Color32::from_rgb(0xC6, 0xC6, 0xC6));
    let a_rect = egui::Rect::from_min_size(
        pos2(full.left() + 18.0, t_rect.bottom() + 4.0),
        vec2((a_galley.size().x + 18.0).min(max_tag_w), 25.0),
    );
    ui.painter().rect_filled(a_rect, CornerRadius::same(2), Color32::BLACK);
    ui.painter().text(
        pos2(a_rect.left() + 9.0, a_rect.center().y),
        Align2::LEFT_CENTER,
        a_str,
        a_font,
        Color32::from_rgb(0xC6, 0xC6, 0xC6),
    );

    // Top-right vertical white circle buttons (#F3F3F3 bg, black icon)
    let bx = full.right() - 36.0;
    let light_bg = Color32::from_rgb(0xF3, 0xF3, 0xF3);
    let mut c1_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(bx, full.top() + 44.0), vec2(38.0, 38.0))),
    );
    if circle_icon_button(&mut c1_ui, IconKind::ChevronDown, 36.0, 19.0, light_bg, Color32::BLACK, "Медиатека и поиск").clicked() {
        act.open_view = Some(AppView::Search);
    }
    let mut c2_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(bx, full.top() + 92.0), vec2(38.0, 38.0))),
    );
    if circle_icon_button(&mut c2_ui, IconKind::Search, 36.0, 17.0, light_bg, Color32::BLACK, "Поиск (Ctrl+F)").clicked() {
        act.open_view = Some(AppView::Search);
    }

    // Floating translucent circle transport buttons right over artwork
    let mid_x = full.center().x;
    let wave_h = 112.0;
    let wave_bottom = art_rect.bottom() - 78.0;
    let wave_top = wave_bottom - wave_h;
    let tr_top = a_rect.bottom() + 20.0;
    let tr_y = (tr_top + wave_top) * 0.5;
    let circle_dark = with_alpha(Color32::BLACK, 0.52);

    let mut pr_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid_x - 86.0, tr_y), vec2(58.0, 58.0))),
    );
    if circle_icon_button(&mut pr_ui, IconKind::Prev, 56.0, 24.0, circle_dark, Color32::WHITE, "Предыдущий (←)").clicked() {
        act.prev = true;
    }
    let mut pl_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid_x, tr_y), vec2(74.0, 74.0))),
    );
    if circle_icon_button(
        &mut pl_ui,
        if st.playing { IconKind::Pause } else { IconKind::Play },
        72.0,
        30.0,
        circle_dark,
        Color32::WHITE,
        "Пауза / Воспр. (Space)",
    )
    .clicked()
    {
        act.toggle_play = true;
    }
    let mut nx_ui = ui.new_child(
        egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(mid_x + 86.0, tr_y), vec2(58.0, 58.0))),
    );
    if circle_icon_button(&mut nx_ui, IconKind::Next, 56.0, 24.0, circle_dark, Color32::WHITE, "Следующий (→)").clicked() {
        act.next = true;
    }

    // FULL-WIDTH edge-to-edge SoundCloud RMS waveform!
    let (dur, prog) = track_dur_prog(st);
    let wf_rect = egui::Rect::from_min_max(pos2(full.left(), wave_top), pos2(full.right(), wave_bottom));
    let mut wf_ui = ui.new_child(egui::UiBuilder::new().max_rect(wf_rect));
    let sc_wf_pal = SkinPalette {
        fill: Color32::from_rgb(0xFF, 0x55, 0x00),
        text: Color32::from_rgb(0xE6, 0xE6, 0xE6),
        thumb: Color32::WHITE,
        surface: Color32::from_rgb(0x28, 0x28, 0x28),
        ..*pal
    };
    if let Some(f) = waveform_seekbar(&mut wf_ui, wf_rect.width(), wave_h, st.waveform, prog, dur, &sc_wf_pal, st.live_level) {
        act.seek_frac = Some(f);
    }

    // Signature centered BLACK time pill sitting on waveform baseline (`0:00 | 3:24`)
    let t_left = format_time(st.position_sec);
    let t_right = format_time(dur);
    let pill_str = format!("{t_left}  |  {t_right}");
    let pf = font_mono(11.0);
    let pg = ui.painter().layout_no_wrap(pill_str.clone(), pf.clone(), Color32::WHITE);
    let pill_rect = egui::Rect::from_center_size(
        pos2(mid_x, wave_top + wave_h * 0.68),
        vec2(pg.size().x + 20.0, 22.0),
    );
    ui.painter().rect_filled(pill_rect, CornerRadius::same(11), Color32::BLACK);
    let left_g = ui.painter().layout_no_wrap(t_left.clone(), pf.clone(), Color32::WHITE);
    let sep_g = ui.painter().layout_no_wrap("  |  ".to_string(), pf.clone(), Color32::from_rgb(0x9E, 0x9E, 0x9E));
    let total_w = pg.size().x;
    let sx = pill_rect.center().x - total_w * 0.5;
    ui.painter().text(pos2(sx, pill_rect.center().y), Align2::LEFT_CENTER, t_left, pf.clone(), Color32::WHITE);
    ui.painter().text(pos2(sx + left_g.size().x, pill_rect.center().y), Align2::LEFT_CENTER, "  |  ", pf.clone(), Color32::from_rgb(0x9E, 0x9E, 0x9E));
    ui.painter().text(pos2(sx + left_g.size().x + sep_g.size().x, pill_rect.center().y), Align2::LEFT_CENTER, t_right, pf, Color32::from_rgb(0xC6, 0xC6, 0xC6));

    // Signature dark translucent search pill bar right above bottom bar (opens clean Search screen!)
    let bar_w = (full.width() - 32.0).clamp(240.0, 520.0);
    let search_bar = egui::Rect::from_center_size(
        pos2(mid_x, art_rect.bottom() - 36.0),
        vec2(bar_w, 42.0),
    );
    let sbar_resp = ui.interact(search_bar, ui.id().with("sc_search_bar"), Sense::click());
    if sbar_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    ui.painter().rect_filled(
        search_bar,
        CornerRadius::same(21),
        with_alpha(Color32::BLACK, if sbar_resp.hovered() { 0.80 } else { 0.68 }),
    );
    ui.painter().rect_stroke(
        search_bar,
        CornerRadius::same(21),
        Stroke::new(1.0, with_alpha(Color32::WHITE, 0.22)),
        StrokeKind::Inside,
    );
    draw_icon(
        ui.painter(),
        pos2(search_bar.left() + 22.0, search_bar.center().y),
        15.0,
        IconKind::Search,
        Color32::from_rgb(0xC6, 0xC6, 0xC6),
    );
    ui.painter().text(
        pos2(search_bar.left() + 40.0, search_bar.center().y),
        Align2::LEFT_CENTER,
        "Поиск треков и медиатека...",
        font_reg(13.0),
        Color32::from_rgb(0xC6, 0xC6, 0xC6),
    );
    if sbar_resp.on_hover_text("Открыть поиск (Ctrl+F)").clicked() {
        act.open_view = Some(AppView::Search);
    }

    // Bottom 5-icon evenly spaced SoundCloud bar
    let items: [(IconKind, Color32, &str, u8); 5] = [
        (
            if st.favorite { IconKind::HeartFilled } else { IconKind::Heart },
            if st.favorite { Color32::from_rgb(0xFF, 0x55, 0x00) } else { Color32::WHITE },
            "Избранное",
            0,
        ),
        (IconKind::Comment, Color32::WHITE, "Текст песни (L)", 1),
        (IconKind::ListBullets, Color32::WHITE, "Плейлисты", 2),
        (IconKind::QueueList, Color32::WHITE, "Очередь (Q)", 3),
        (IconKind::MoreV, Color32::WHITE, "Настройки, темы и EQ", 4),
    ];
    let step = full.width() / 5.0;
    for (i, (kind, col, tip, id)) in items.into_iter().enumerate() {
        let cx = full.left() + step * (i as f32 + 0.5);
        let mut i_ui = ui.new_child(
            egui::UiBuilder::new().max_rect(egui::Rect::from_center_size(pos2(cx, bot_bar.center().y), vec2(44.0, 44.0))),
        );
        if icon_button(&mut i_ui, kind, 40.0, 21.0, col, Color32::from_rgb(0x2A, 0x2A, 0x2A), tip).clicked() {
            match id {
                0 => {
                    if st.track.is_some() {
                        act.toggle_favorite = true;
                    } else {
                        act.add_folder = true;
                    }
                }
                1 => act.open_view = Some(AppView::Lyrics),
                2 => act.open_view = Some(AppView::Playlists),
                3 => act.open_view = Some(AppView::Queue),
                _ => act.open_view = Some(AppView::Settings),
            }
        }
    }

    act
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}
