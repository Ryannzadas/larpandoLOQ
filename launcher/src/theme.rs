use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

// Palette: Deep Obsidian + Glass Slate + Lenovo LOQ Crimson & Ice Cyan accents
pub const BG_BASE: Color32 = Color32::from_rgb(10, 12, 18);
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(14, 17, 25);
pub const BG_CARD: Color32 = Color32::from_rgb(20, 24, 35);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(26, 31, 45);
pub const BG_INPUT: Color32 = Color32::from_rgb(13, 16, 24);
pub const BORDER_DIM: Color32 = Color32::from_rgb(36, 43, 62);
pub const BORDER_BRIGHT: Color32 = Color32::from_rgb(62, 74, 104);

pub const LOQ_RED: Color32 = Color32::from_rgb(235, 52, 72);
pub const LOQ_RED_HOVER: Color32 = Color32::from_rgb(252, 74, 93);
pub const LOQ_RED_SOFT: Color32 = Color32::from_rgba_premultiplied(235, 52, 72, 34);
pub const LOQ_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const LOQ_CYAN_SOFT: Color32 = Color32::from_rgba_premultiplied(56, 189, 248, 28);
pub const LOQ_PURPLE: Color32 = Color32::from_rgb(168, 85, 247);

pub const OK_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
pub const OK_GREEN_SOFT: Color32 = Color32::from_rgba_premultiplied(34, 197, 94, 30);
pub const WARN_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const WARN_AMBER_SOFT: Color32 = Color32::from_rgba_premultiplied(251, 191, 36, 28);
pub const ERR_RED: Color32 = Color32::from_rgb(248, 113, 113);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(241, 245, 249);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 163, 184);
pub const TEXT_DIM: Color32 = Color32::from_rgb(100, 116, 139);

/// Installs Windows 11 Segoe UI (when present) and configures our modern dark styling.
pub fn configure_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    install_system_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 7.0);
    style.spacing.interact_size = Vec2::new(40.0, 26.0);
    style.spacing.slider_width = 210.0;
    style.visuals = build_visuals();
    ctx.set_style(style);
}

fn build_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_BASE;
    v.window_fill = BG_CARD;
    v.extreme_bg_color = BG_INPUT;
    v.faint_bg_color = Color32::from_rgb(18, 22, 32);
    v.override_text_color = Some(TEXT_PRIMARY);
    v.selection.bg_fill = LOQ_RED;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.weak_bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_DIM);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = Color32::from_rgb(28, 34, 49);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(25, 30, 44);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_DIM);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(8);

    v.widgets.hovered.bg_fill = Color32::from_rgb(38, 46, 66);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(35, 42, 60);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_BRIGHT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(8);

    v.widgets.active.bg_fill = LOQ_RED;
    v.widgets.active.weak_bg_fill = LOQ_RED;
    v.widgets.active.bg_stroke = Stroke::new(1.0, LOQ_RED_HOVER);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(8);

    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v
}

fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let candidates = [
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("segoe_ui".into(), Arc::new(FontData::from_owned(bytes)));
            if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
                prop.insert(0, "segoe_ui".into());
            }
            break;
        }
    }
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\consola.ttf") {
        fonts
            .font_data
            .insert("consolas".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
            mono.insert(0, "consolas".into());
        }
    }
    ctx.set_fonts(fonts);
}

/// Procedurally builds a crisp 64×64 LOQ obsidian+crimson window/taskbar icon (no external PNG needed).
pub fn build_app_icon() -> egui::IconData {
    const W: usize = 64;
    const H: usize = 64;
    let mut rgba = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let idx = (y * W + x) * 4;
            // Rounded square mask (radius 14)
            let fx = (x as f32 - 31.5).abs();
            let fy = (y as f32 - 31.5).abs();
            let qx = (fx - 18.0).max(0.0);
            let qy = (fy - 18.0).max(0.0);
            let dist = (qx * qx + qy * qy).sqrt();
            if dist > 13.5 {
                continue;
            }
            let alpha = ((13.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;

            // Background diagonal obsidian -> deep crimson glow
            let t = (x as f32 * 0.65 + y as f32 * 0.35) / 64.0;
            let mut r = (16.0 + t * 28.0) as u8;
            let mut g = (19.0 + t * 8.0) as u8;
            let mut b = (30.0 + t * 14.0) as u8;

            // Crimson border rim
            if dist > 11.2 {
                r = 235;
                g = 52;
                b = 72;
            }

            // Stylized bold "L" + diagonal crimson accent slash inside
            let in_l_vert = (17..=26).contains(&x) && (15..=48).contains(&y);
            let in_l_horiz = (17..=46).contains(&x) && (40..=48).contains(&y);
            let in_slash = (34..=47).contains(&x)
                && (15..=35).contains(&y)
                && ((x as i32 - 34) + (y as i32 - 15)) >= 10
                && ((x as i32 - 34) + (y as i32 - 15)) <= 20;

            if in_l_vert || in_l_horiz {
                r = 245;
                g = 247;
                b = 252;
            } else if in_slash {
                r = 235;
                g = 52;
                b = 72;
            }

            rgba[idx] = r;
            rgba[idx + 1] = g;
            rgba[idx + 2] = b;
            rgba[idx + 3] = alpha;
        }
    }
    egui::IconData {
        rgba,
        width: W as u32,
        height: H as u32,
    }
}

/// Elevated glass-style card with rounded corners and clean padding.
pub fn glass_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_DIM))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
}

/// Small colored status pill badge (`✓ OK`, `★ RECOMENDADO`, `RT OFF`, etc.).
pub fn pill_badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.linear_multiply(0.55)))
        .corner_radius(CornerRadius::same(20))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

/// KPI metric card with subtle top accent line, large primary value, and secondary caption.
pub fn kpi_tile(ui: &mut Ui, width: f32, accent: Color32, label: &str, value: &str, sub: &str, bar_frac: Option<f32>) {
    let frame = egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_DIM))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::same(13));
    let inner = frame.show(ui, |ui| {
        ui.set_width(width);
        ui.set_min_height(84.0);
        ui.label(RichText::new(label.to_uppercase()).size(10.5).strong().color(TEXT_DIM));
        ui.add_space(4.0);
        ui.label(RichText::new(value).size(19.0).strong().color(TEXT_PRIMARY));
        ui.add_space(3.0);
        if let Some(frac) = bar_frac {
            progress_gauge(ui, frac, accent);
            ui.add_space(4.0);
        }
        ui.label(RichText::new(sub).size(11.5).color(TEXT_SECONDARY));
    });
    // Paint a thin glowing accent bar along the top edge
    let rect = inner.response.rect;
    let bar_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 14.0, rect.top() + 1.0),
        Pos2::new(rect.left() + 58.0, rect.top() + 3.5),
    );
    ui.painter().rect_filled(bar_rect, CornerRadius::same(2), accent);
}

/// Sleek horizontal progress bar gauge.
pub fn progress_gauge(ui: &mut Ui, frac: f32, fill_color: Color32) {
    let desired = Vec2::new(ui.available_width(), 6.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), Color32::from_rgb(30, 36, 52));
    let filled_w = rect.width() * frac.clamp(0.0, 1.0);
    if filled_w > 1.0 {
        let filled = Rect::from_min_size(rect.min, Vec2::new(filled_w, rect.height()));
        painter.rect_filled(filled, CornerRadius::same(3), fill_color);
    }
}

/// Smooth modern pill toggle switch (replaces boxy checkboxes for key settings).
pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let desired = Vec2::new(42.0, 22.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let painter = ui.painter();

    let bg = Color32::from_rgb(
        lerp_u8(42, LOQ_RED.r(), how_on),
        lerp_u8(49, LOQ_RED.g(), how_on),
        lerp_u8(68, LOQ_RED.b(), how_on),
    );
    let border = if resp.hovered() { BORDER_BRIGHT } else { BORDER_DIM };
    painter.rect(
        rect,
        CornerRadius::same(11),
        bg,
        Stroke::new(1.0, if *on { LOQ_RED_HOVER } else { border }),
        StrokeKind::Inside,
    );

    let radius = rect.height() * 0.38;
    let cx = egui::lerp((rect.left() + radius + 3.5)..=(rect.right() - radius - 3.5), how_on);
    painter.circle_filled(Pos2::new(cx, rect.center().y), radius, Color32::WHITE);
    resp
}

/// Modern horizontal segmented pill selector (e.g. `OFF | 2x | 3x | 4x`).
pub fn segmented_strings(ui: &mut Ui, current: &mut String, options: &[(&str, &str)], dirty: &mut bool) {
    egui::Frame::new()
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0, BORDER_DIM))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for &(val, label) in options {
                    let selected = current.eq_ignore_ascii_case(val);
                    let fill = if selected { LOQ_RED } else { Color32::TRANSPARENT };
                    let text_col = if selected { Color32::WHITE } else { TEXT_SECONDARY };
                    let btn = egui::Button::new(RichText::new(label).size(12.5).strong().color(text_col))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).clicked() && !selected {
                        *current = val.to_string();
                        *dirty = true;
                    }
                }
            });
        });
}

/// Custom-painted gradient Hero Banner container (diagonal crimson-obsidian glow + subtle cyber lines).
pub fn hero_banner(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let available_w = ui.available_width();
    let frame = egui::Frame::new()
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::new(1.0, Color32::from_rgb(76, 38, 52)))
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::symmetric(20, 18));

    let prepared = frame.begin(ui);
    let start_pos = prepared.content_ui.cursor().min;
    // Reserve background shape slot before drawing inner widgets so gradient stays behind text.
    let bg_idx = ui.painter().add(Shape::Noop);
    let mut prepared = prepared;
    prepared.content_ui.set_width(available_w - 40.0);
    add_contents(&mut prepared.content_ui);
    let resp = prepared.end(ui);
    let rect = resp.rect;
    let _ = start_pos;

    let mut shapes = Vec::new();
    // Base fill
    shapes.push(Shape::rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(20, 18, 28)));

    // Smooth horizontal gradient strips (deep crimson-tinted left -> midnight slate right)
    const BANDS: usize = 16;
    for i in 0..BANDS {
        let t0 = i as f32 / BANDS as f32;
        let t1 = (i + 1) as f32 / BANDS as f32;
        let x0 = rect.left() + rect.width() * t0;
        let x1 = rect.left() + rect.width() * t1;
        let band = Rect::from_min_max(Pos2::new(x0, rect.top()), Pos2::new(x1, rect.bottom()));
        let mix = 1.0 - t0;
        let col = Color32::from_rgba_unmultiplied(
            lerp_u8(16, 78, mix * mix),
            lerp_u8(22, 18, mix * mix),
            lerp_u8(36, 34, mix * mix),
            210,
        );
        let cr = if i == 0 {
            CornerRadius { nw: 14, sw: 14, ne: 0, se: 0 }
        } else if i + 1 == BANDS {
            CornerRadius { nw: 0, sw: 0, ne: 14, se: 14 }
        } else {
            CornerRadius::ZERO
        };
        shapes.push(Shape::rect_filled(band, cr, col));
    }

    // Subtle geometric diagonal accent stripes on the right half
    let stripe_col = Color32::from_rgba_unmultiplied(235, 52, 72, 18);
    for k in 0..5 {
        let offset = k as f32 * 26.0;
        let p1 = Pos2::new(rect.right() - 220.0 + offset, rect.bottom());
        let p2 = Pos2::new(rect.right() - 165.0 + offset, rect.top());
        shapes.push(Shape::line_segment([p1, p2], Stroke::new(2.0, stripe_col)));
    }

    // Top-left glowing crimson bar
    let accent_bar = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.top() + 14.0),
        Pos2::new(rect.left() + 4.5, rect.bottom() - 14.0),
    );
    shapes.push(Shape::rect_filled(accent_bar, CornerRadius::same(2), LOQ_RED));

    ui.painter().set(bg_idx, Shape::Vec(shapes));
}

/// Custom sidebar brand emblem ("L" badge + title).
pub fn sidebar_brand(ui: &mut Ui) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(9), LOQ_RED);
        p.rect_stroke(
            rect,
            CornerRadius::same(9),
            Stroke::new(1.0, LOQ_RED_HOVER),
            StrokeKind::Inside,
        );
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            "L",
            FontId::proportional(21.0),
            Color32::WHITE,
        );
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new("larpandoLOQ").size(18.0).strong().color(Color32::WHITE));
            ui.label(RichText::new("LOQ / RTX EDITION").size(10.0).strong().color(LOQ_RED));
        });
    });
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}
