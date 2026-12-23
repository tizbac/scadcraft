//! Dark "workshop" palette and egui style for SCADCraft.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals, vec2};

pub const BG: Color32 = Color32::from_rgb(10, 14, 20);
pub const PANEL: Color32 = Color32::from_rgb(15, 20, 28);
pub const PANEL_2: Color32 = Color32::from_rgb(20, 27, 37);
pub const PANEL_3: Color32 = Color32::from_rgb(26, 35, 48);
pub const EDITOR_BG: Color32 = Color32::from_rgb(13, 18, 26);
pub const BORDER: Color32 = Color32::from_rgb(34, 46, 62);
pub const BORDER_SOFT: Color32 = Color32::from_rgb(27, 37, 50);
pub const TEXT: Color32 = Color32::from_rgb(231, 237, 245);
pub const MUTED: Color32 = Color32::from_rgb(140, 155, 176);
pub const FAINT: Color32 = Color32::from_rgb(95, 111, 132);
pub const ACCENT: Color32 = Color32::from_rgb(245, 185, 66);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 202, 92);
pub const ACCENT_INK: Color32 = Color32::from_rgb(29, 20, 3);
pub const TEAL: Color32 = Color32::from_rgb(79, 209, 197);
pub const RED: Color32 = Color32::from_rgb(255, 107, 107);
pub const WARN: Color32 = Color32::from_rgb(255, 210, 122);
pub const GREEN: Color32 = Color32::from_rgb(110, 231, 168);
pub const BLUE: Color32 = Color32::from_rgb(124, 183, 255);
pub const PURPLE: Color32 = Color32::from_rgb(199, 146, 234);

pub const MONO_SIZE: f32 = 13.0;

pub fn mono() -> FontId {
    FontId::new(MONO_SIZE, FontFamily::Monospace)
}

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.panel_fill = PANEL;
    visuals.window_fill = PANEL;
    visuals.extreme_bg_color = EDITOR_BG;
    visuals.faint_bg_color = PANEL_2;
    visuals.code_bg_color = PANEL_2;
    visuals.hyperlink_color = ACCENT;
    visuals.warn_fg_color = WARN;
    visuals.error_fg_color = RED;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(245, 185, 66, 62);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.noninteractive.bg_fill = PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SOFT);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(8);
    visuals.widgets.inactive.bg_fill = PANEL_2;
    visuals.widgets.inactive.weak_bg_fill = PANEL_2;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, Color32::from_rgb(207, 216, 228));
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = PANEL_3;
    visuals.widgets.hovered.weak_bg_fill = PANEL_3;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(58, 74, 96));
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = Color32::from_rgb(245, 185, 66);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(245, 185, 66);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_HOVER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, ACCENT_INK);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.open.bg_fill = PANEL_3;
    visuals.widgets.open.weak_bg_fill = PANEL_3;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.open.corner_radius = CornerRadius::same(8);
    // Always use the dark workshop theme, including in browsers whose system
    // preference is light; egui otherwise picks the light widget palette.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals(visuals);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = vec2(8.0, 6.0);
        s.spacing.button_padding = vec2(11.0, 6.0);
        s.spacing.interact_size = vec2(36.0, 28.0);
        s.spacing.slider_width = 150.0;
        s.spacing.combo_width = 190.0;
        s.spacing.indent = 16.0;
        s.spacing.scroll.bar_width = 8.0;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(13.0));
        s.text_styles
            .insert(TextStyle::Small, FontId::proportional(11.0));
        s.text_styles
            .insert(TextStyle::Heading, FontId::proportional(18.0));
        s.text_styles.insert(TextStyle::Monospace, mono());
    });
}

pub fn primary_button<'a>(text: impl Into<egui::WidgetText>) -> egui::Button<'a> {
    let text = text.into().color(ACCENT_INK).strong();
    egui::Button::new(text)
        .fill(ACCENT)
        .stroke(Stroke::new(1.0, ACCENT_HOVER))
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(82.0, 30.0))
}

pub fn ghost_button<'a>(text: impl Into<egui::WidgetText>) -> egui::Button<'a> {
    let text = text.into().color(Color32::from_rgb(207, 216, 228));
    egui::Button::new(text)
        .fill(PANEL_2)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .min_size(vec2(0.0, 30.0))
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgba_unmultiplied(12, 17, 24, 205))
        .stroke(Stroke::new(
            1.0,
            Color32::from_rgba_unmultiplied(52, 68, 90, 150),
        ))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(9, 5))
}

/// Very small vertical gradient painted with horizontal bands (egui shapes have
/// no native gradient brush).
pub fn paint_vertical_gradient(
    painter: &egui::Painter,
    rect: egui::Rect,
    top: Color32,
    bottom: Color32,
    bands: usize,
) {
    let bands = bands.max(1);
    for i in 0..bands {
        let t0 = i as f32 / bands as f32;
        let t1 = (i + 1) as f32 / bands as f32;
        let y0 = rect.top() + rect.height() * t0;
        let y1 = rect.top() + rect.height() * t1;
        let t = (t0 + t1) * 0.5;
        let c = Color32::from_rgb(
            lerp_u8(top.r(), bottom.r(), t),
            lerp_u8(top.g(), bottom.g(), t),
            lerp_u8(top.b(), bottom.b(), t),
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), y0),
                egui::pos2(rect.right(), y1 + 0.5),
            ),
            0.0,
            c,
        );
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}
