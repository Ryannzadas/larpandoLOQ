use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Margin, Pos2, Rect,
    Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

// Palette: Deep Carbon Obsidian + Lenovo LOQ Crimson (clean, zero invalid premultiplied alpha)
pub const BG_SIDEBAR: Color32 = Color32::from_rgb(10, 11, 14);
pub const BG_BASE: Color32 = Color32::from_rgb(17, 18, 23);
pub const BG_CARD: Color32 = Color32::from_rgb(23, 25, 32);
pub const BG_CARD_HOVER: Color32 = Color32::from_rgb(30, 33, 42);
pub const BG_INPUT: Color32 = Color32::from_rgb(12, 13, 18);
pub const BG_NAV_ACTIVE: Color32 = Color32::from_rgb(28, 30, 38);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(31, 34, 44);
pub const BORDER_DIM: Color32 = Color32::from_rgb(39, 43, 56);
pub const BORDER_BRIGHT: Color32 = Color32::from_rgb(66, 73, 94);

pub const LOQ_RED: Color32 = Color32::from_rgb(235, 59, 82);
pub const LOQ_RED_HOVER: Color32 = Color32::from_rgb(250, 82, 104);
pub const LOQ_RED_BG: Color32 = Color32::from_rgb(46, 20, 27);

pub const LOQ_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
pub const LOQ_CYAN_BG: Color32 = Color32::from_rgb(18, 38, 52);

pub const LOQ_PURPLE: Color32 = Color32::from_rgb(168, 85, 247);
pub const LOQ_PURPLE_BG: Color32 = Color32::from_rgb(37, 24, 54);

pub const OK_GREEN: Color32 = Color32::from_rgb(34, 197, 94);
pub const OK_GREEN_BG: Color32 = Color32::from_rgb(17, 42, 28);

pub const WARN_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
pub const WARN_AMBER_BG: Color32 = Color32::from_rgb(46, 35, 16);

pub const ERR_RED: Color32 = Color32::from_rgb(248, 113, 113);

pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 246, 250);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(148, 158, 176);
pub const TEXT_DIM: Color32 = Color32::from_rgb(100, 110, 130);

/// Vector icon variants painted cleanly with `egui::Painter` (never broken font squares).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavIcon {
    Play,
    Profiles,
    Setup,
    Sliders,
    Console,
}

/// Installs Windows 11 Segoe UI + Consolas and configures crisp dark styling.
pub fn configure_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    install_system_fonts(ctx);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(12.0, 6.0);
    style.spacing.interact_size = Vec2::new(38.0, 26.0);
    style.spacing.slider_width = 210.0;
    style.spacing.combo_width = 148.0;
    style.visuals = build_visuals();
    ctx.set_style(style);
}

fn build_visuals() -> egui::Visuals {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_BASE;
    v.window_fill = BG_CARD;
    v.extreme_bg_color = BG_INPUT;
    v.faint_bg_color = Color32::from_rgb(20, 22, 28);
    v.override_text_color = Some(TEXT_PRIMARY);
    v.selection.bg_fill = LOQ_RED;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    v.widgets.noninteractive.bg_fill = BG_CARD;
    v.widgets.noninteractive.weak_bg_fill = BG_CARD;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(7);

    v.widgets.inactive.bg_fill = Color32::from_rgb(26, 29, 38);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(22, 24, 31);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_DIM);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    v.widgets.inactive.corner_radius = CornerRadius::same(7);

    v.widgets.hovered.bg_fill = Color32::from_rgb(35, 39, 51);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(31, 34, 44);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, BORDER_BRIGHT);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.hovered.corner_radius = CornerRadius::same(7);

    v.widgets.active.bg_fill = LOQ_RED;
    v.widgets.active.weak_bg_fill = LOQ_RED;
    v.widgets.active.bg_stroke = Stroke::new(1.0, LOQ_RED_HOVER);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(7);

    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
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

/// Procedurally builds a crisp 64×64 LOQ obsidian+crimson window/taskbar icon.
pub fn build_app_icon() -> egui::IconData {
    const W: usize = 64;
    const H: usize = 64;
    let mut rgba = vec![0u8; W * H * 4];
    for y in 0..H {
        for x in 0..W {
            let idx = (y * W + x) * 4;
            let fx = (x as f32 - 31.5).abs();
            let fy = (y as f32 - 31.5).abs();
            let qx = (fx - 18.0).max(0.0);
            let qy = (fy - 18.0).max(0.0);
            let dist = (qx * qx + qy * qy).sqrt();
            if dist > 13.5 {
                continue;
            }
            let alpha = ((13.5 - dist).clamp(0.0, 1.0) * 255.0) as u8;

            let t = (x as f32 * 0.65 + y as f32 * 0.35) / 64.0;
            let mut r = (14.0 + t * 24.0) as u8;
            let mut g = (15.0 + t * 7.0) as u8;
            let mut b = (22.0 + t * 12.0) as u8;

            if dist > 11.2 {
                r = LOQ_RED.r();
                g = LOQ_RED.g();
                b = LOQ_RED.b();
            }

            let in_l_vert = (17..=26).contains(&x) && (15..=48).contains(&y);
            let in_l_horiz = (17..=46).contains(&x) && (40..=48).contains(&y);
            let in_slash = (34..=47).contains(&x)
                && (15..=35).contains(&y)
                && ((x as i32 - 34) + (y as i32 - 15)) >= 10
                && ((x as i32 - 34) + (y as i32 - 15)) <= 20;

            if in_l_vert || in_l_horiz {
                r = 248;
                g = 250;
                b = 252;
            } else if in_slash {
                r = LOQ_RED.r();
                g = LOQ_RED.g();
                b = LOQ_RED.b();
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

/// Paints a crisp 16×16 vector navigation icon.
pub fn paint_nav_icon(ui: &mut Ui, icon: NavIcon, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let stroke = Stroke::new(1.5, color);

    match icon {
        NavIcon::Play => {
            let pts = vec![
                Pos2::new(c.x - 4.0, c.y - 5.5),
                Pos2::new(c.x + 5.5, c.y),
                Pos2::new(c.x - 4.0, c.y + 5.5),
            ];
            p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        NavIcon::Profiles => {
            // Three stacked layer diamonds
            let top = vec![
                Pos2::new(c.x, c.y - 6.0),
                Pos2::new(c.x + 6.5, c.y - 2.2),
                Pos2::new(c.x, c.y + 1.5),
                Pos2::new(c.x - 6.5, c.y - 2.2),
            ];
            p.add(Shape::closed_line(top, stroke));
            p.line_segment([Pos2::new(c.x - 6.0, c.y + 1.5), Pos2::new(c.x, c.y + 4.8)], stroke);
            p.line_segment([Pos2::new(c.x, c.y + 4.8), Pos2::new(c.x + 6.0, c.y + 1.5)], stroke);
            p.line_segment([Pos2::new(c.x - 5.5, c.y + 4.2), Pos2::new(c.x, c.y + 7.2)], stroke);
            p.line_segment([Pos2::new(c.x, c.y + 7.2), Pos2::new(c.x + 5.5, c.y + 4.2)], stroke);
        }
        NavIcon::Setup => {
            // Shield + check
            let shield = vec![
                Pos2::new(c.x, c.y - 6.5),
                Pos2::new(c.x + 5.5, c.y - 4.2),
                Pos2::new(c.x + 5.0, c.y + 1.5),
                Pos2::new(c.x, c.y + 6.5),
                Pos2::new(c.x - 5.0, c.y + 1.5),
                Pos2::new(c.x - 5.5, c.y - 4.2),
            ];
            p.add(Shape::closed_line(shield, stroke));
            p.line_segment([Pos2::new(c.x - 2.2, c.y + 0.2), Pos2::new(c.x - 0.3, c.y + 2.2)], stroke);
            p.line_segment([Pos2::new(c.x - 0.3, c.y + 2.2), Pos2::new(c.x + 2.8, c.y - 1.8)], stroke);
        }
        NavIcon::Sliders => {
            // Three horizontal slider tracks with knobs
            for (dy, kx) in [(-4.5, -2.5), (0.0, 2.5), (4.5, -1.0)] {
                let y = c.y + dy;
                p.line_segment([Pos2::new(c.x - 6.5, y), Pos2::new(c.x + 6.5, y)], stroke);
                p.circle_filled(Pos2::new(c.x + kx, y), 2.3, color);
            }
        }
        NavIcon::Console => {
            // Rounded terminal box with `>_`
            let box_rect = Rect::from_center_size(c, Vec2::new(13.5, 11.5));
            p.rect_stroke(box_rect, CornerRadius::same(2), stroke, StrokeKind::Inside);
            p.line_segment([Pos2::new(c.x - 4.0, c.y - 2.3), Pos2::new(c.x - 1.4, c.y)], stroke);
            p.line_segment([Pos2::new(c.x - 4.0, c.y + 2.3), Pos2::new(c.x - 1.4, c.y)], stroke);
            p.line_segment([Pos2::new(c.x + 0.4, c.y + 2.2), Pos2::new(c.x + 4.0, c.y + 2.2)], stroke);
        }
    }
}

/// Bold sidebar brand header (clean typographic mark + solid Crimson pill tag).
pub fn sidebar_brand(ui: &mut Ui) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 5.0;
        ui.label(
            RichText::new("LARPANDO")
                .size(22.0)
                .strong()
                .color(Color32::WHITE),
        );
        egui::Frame::new()
            .fill(LOQ_RED)
            .corner_radius(CornerRadius::same(4))
            .inner_margin(Margin::symmetric(7, 2))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("LOQ • 4 GB EDITION")
                        .size(10.0)
                        .strong()
                        .color(Color32::WHITE),
                );
            });
    });
}

/// Elevated surface card with clean 1px border (always vertical interior layout).
pub fn surface_card(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical(add_contents);
        });
}

/// High-contrast pill badge using solid dark background tint + readable bright foreground.
pub fn pill_badge(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.linear_multiply(0.45)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(fg));
        });
}

/// Paints a small crisp 7px status dot inline.
pub fn status_dot(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(8.0, 14.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 3.6, color);
}

/// Thin 1px horizontal hairline divider matching Vodka's clean row separators.
pub fn hairline(ui: &mut Ui) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [Pos2::new(rect.left(), rect.center().y), Pos2::new(rect.right(), rect.center().y)],
        Stroke::new(1.0, BORDER_SUBTLE),
    );
}

/// Smooth modern pill toggle switch.
pub fn toggle_switch(ui: &mut Ui, on: &mut bool) -> Response {
    let desired = Vec2::new(44.0, 24.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let painter = ui.painter();

    let bg = Color32::from_rgb(
        lerp_u8(40, LOQ_RED.r(), how_on),
        lerp_u8(44, LOQ_RED.g(), how_on),
        lerp_u8(56, LOQ_RED.b(), how_on),
    );
    let border = if *on {
        LOQ_RED_HOVER
    } else if resp.hovered() {
        BORDER_BRIGHT
    } else {
        BORDER_DIM
    };
    painter.rect(
        rect,
        CornerRadius::same(12),
        bg,
        Stroke::new(1.0, border),
        StrokeKind::Inside,
    );

    let radius = rect.height() * 0.37;
    let cx = egui::lerp((rect.left() + radius + 3.5)..=(rect.right() - radius - 3.5), how_on);
    painter.circle_filled(Pos2::new(cx, rect.center().y), radius, Color32::WHITE);
    resp
}

/// Clean segmented pill selector (e.g. `Off | DLSS | FSR`) returning `true` if changed.
pub fn segmented_strings(ui: &mut Ui, current: &mut String, options: &[(&str, &str)]) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut draw_opt = |val: &str, label: &str| {
                    let selected = current.eq_ignore_ascii_case(val);
                    let fill = if selected { LOQ_RED } else { Color32::TRANSPARENT };
                    let text_col = if selected { Color32::WHITE } else { TEXT_SECONDARY };
                    let btn = egui::Button::new(RichText::new(label).size(12.0).strong().color(text_col))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).clicked() && !selected {
                        *current = val.to_string();
                        changed = true;
                    }
                };
                if rtl {
                    for &(val, label) in options.iter().rev() {
                        draw_opt(val, label);
                    }
                } else {
                    for &(val, label) in options {
                        draw_opt(val, label);
                    }
                }
            });
        });
    changed
}

/// Clean segmented selector for numeric values (FPS cap, stream budget, etc.).
pub fn segmented_u32(ui: &mut Ui, current: &mut u32, options: &[(u32, &str)]) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(BG_INPUT)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            let rtl = ui.layout().main_dir() == egui::Direction::RightToLeft;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let mut draw_opt = |val: u32, label: &str| {
                    let selected = *current == val;
                    let fill = if selected { LOQ_RED } else { Color32::TRANSPARENT };
                    let text_col = if selected { Color32::WHITE } else { TEXT_SECONDARY };
                    let btn = egui::Button::new(RichText::new(label).size(12.0).strong().color(text_col))
                        .fill(fill)
                        .stroke(Stroke::NONE)
                        .corner_radius(CornerRadius::same(6))
                        .min_size(Vec2::new(0.0, 26.0));
                    if ui.add(btn).clicked() && !selected {
                        *current = val;
                        changed = true;
                    }
                };
                if rtl {
                    for &(val, label) in options.iter().rev() {
                        draw_opt(val, label);
                    }
                } else {
                    for &(val, label) in options {
                        draw_opt(val, label);
                    }
                }
            });
        });
    changed
}

/// Clean quick-settings row: Title + Subtitle on the left, interactive controls right-aligned.
pub fn setting_row(ui: &mut Ui, title: &str, subtitle: &str, right_controls: impl FnOnce(&mut Ui)) {
    ui.add_space(5.0);
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).size(13.5).strong().color(TEXT_PRIMARY));
            ui.label(RichText::new(subtitle).size(11.5).color(TEXT_DIM));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right_controls);
    });
    ui.add_space(5.0);
}

/// Paints a small crisp play icon inside a button label area (used by the bottom CTA).
pub fn play_cta_button(ui: &mut Ui, label: &str, enabled: bool, is_running: bool) -> Response {
    let fill = if is_running {
        OK_GREEN
    } else if enabled {
        LOQ_RED
    } else {
        Color32::from_rgb(44, 48, 60)
    };
    let stroke = if is_running {
        Stroke::new(1.0, OK_GREEN)
    } else if enabled {
        Stroke::new(1.0, LOQ_RED_HOVER)
    } else {
        Stroke::new(1.0, BORDER_DIM)
    };
    let text_col = if enabled || is_running {
        Color32::WHITE
    } else {
        TEXT_DIM
    };
    let btn = egui::Button::new(RichText::new(label).size(14.5).strong().color(text_col))
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(148.0, 38.0));
    ui.add_enabled(enabled, btn)
}

/// Clean secondary footer/toolbar button.
pub fn secondary_button(ui: &mut Ui, label: &str) -> Response {
    let btn = egui::Button::new(RichText::new(label).size(12.5).strong().color(TEXT_PRIMARY))
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0, BORDER_DIM))
        .corner_radius(CornerRadius::same(7))
        .min_size(Vec2::new(0.0, 34.0));
    ui.add(btn)
}

/// Custom painted 2-color headline (e.g. `Pronto pra ` + `jogar`).
pub fn split_headline(ui: &mut Ui, white_part: &str, accent_part: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.label(
            RichText::new(white_part)
                .size(26.0)
                .strong()
                .color(Color32::WHITE),
        );
        ui.label(
            RichText::new(accent_part)
                .size(26.0)
                .strong()
                .color(LOQ_RED),
        );
    });
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t.clamp(0.0, 1.0)).round() as u8
}
