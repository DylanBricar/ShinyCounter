mod widgets;

pub use widgets::*;

use eframe::egui;

pub const BG: egui::Color32 = egui::Color32::from_rgb(13, 15, 22);
pub const SURFACE: egui::Color32 = egui::Color32::from_rgb(20, 23, 33);
pub const SURFACE_2: egui::Color32 = egui::Color32::from_rgb(28, 32, 46);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(40, 45, 64);
pub const TEXT: egui::Color32 = egui::Color32::from_rgb(232, 234, 244);
pub const TEXT_DIM: egui::Color32 = egui::Color32::from_rgb(150, 156, 178);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(167, 139, 250); // violet
pub const ACCENT_HOT: egui::Color32 = egui::Color32::from_rgb(196, 181, 253);
pub const SHINY: egui::Color32 = egui::Color32::from_rgb(250, 204, 21); // gold
pub const GOOD: egui::Color32 = egui::Color32::from_rgb(74, 222, 128);
pub const WARN: egui::Color32 = egui::Color32::from_rgb(250, 176, 90);
pub const BAD: egui::Color32 = egui::Color32::from_rgb(244, 114, 122);

/// Re-apply accent-derived colors on the current `Visuals`. Call once per frame
/// after [`install`] so changing the active preset takes effect immediately on
/// all stock egui widgets (buttons, combo boxes, sliders, etc.).
pub fn apply_accent(ctx: &egui::Context, accent: egui::Color32) {
    ctx.global_style_mut(|style| {
        let v = &mut style.visuals;
        let r8 = egui::CornerRadius::same(8);
        v.hyperlink_color = accent;
        v.selection.bg_fill = accent.linear_multiply(0.45);
        v.selection.stroke = egui::Stroke::new(1.0, accent);

        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, accent.linear_multiply(0.65));
        v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT);
        v.widgets.hovered.corner_radius = r8;

        v.widgets.active.bg_fill = accent.linear_multiply(0.85);
        v.widgets.active.weak_bg_fill = accent.linear_multiply(0.85);
        v.widgets.active.bg_stroke = egui::Stroke::new(1.0, accent);
        v.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
        v.widgets.active.corner_radius = r8;
    });
}

pub fn install(ctx: &egui::Context) {
    let mut style = (*ctx.global_style()).clone();
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 11.0);
    style.spacing.window_margin = egui::Margin::same(14);
    style.spacing.menu_margin = egui::Margin::same(8);
    style.spacing.indent = 18.0;
    style.spacing.icon_width = 20.0;
    style.spacing.interact_size = egui::vec2(46.0, 36.0);
    style.spacing.slider_rail_height = 6.0;
    style.spacing.slider_width = 200.0;
    style.spacing.combo_height = 240.0;
    style.spacing.combo_width = 220.0;
    style.spacing.text_edit_width = 200.0;

    style.text_styles = [
        (
            egui::TextStyle::Heading,
            egui::FontId::new(22.0, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Body,
            egui::FontId::new(14.5, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Monospace,
            egui::FontId::new(13.5, egui::FontFamily::Monospace),
        ),
        (
            egui::TextStyle::Button,
            egui::FontId::new(14.5, egui::FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            egui::FontId::new(11.5, egui::FontFamily::Proportional),
        ),
    ]
    .into();

    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = SURFACE;
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURFACE_2;
    v.window_stroke = egui::Stroke::new(1.0, BORDER);
    v.window_corner_radius = egui::CornerRadius::same(12);
    v.menu_corner_radius = egui::CornerRadius::same(10);
    v.popup_shadow.spread = 8;
    v.popup_shadow.blur = 18;
    v.override_text_color = Some(TEXT);
    v.hyperlink_color = ACCENT_HOT;
    v.selection.bg_fill = ACCENT.linear_multiply(0.45);
    v.selection.stroke = egui::Stroke::new(1.0, ACCENT_HOT);
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);

    let r8 = egui::CornerRadius::same(8);
    v.widgets.noninteractive.bg_fill = SURFACE_2;
    v.widgets.noninteractive.weak_bg_fill = SURFACE_2;
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, TEXT_DIM);
    v.widgets.noninteractive.corner_radius = r8;

    v.widgets.inactive.bg_fill = SURFACE_2;
    v.widgets.inactive.weak_bg_fill = SURFACE_2;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, BORDER);
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, TEXT);
    v.widgets.inactive.corner_radius = r8;

    v.widgets.hovered.bg_fill = egui::Color32::from_rgb(45, 50, 72);
    v.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(40, 44, 64);
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, ACCENT.linear_multiply(0.65));
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, TEXT);
    v.widgets.hovered.corner_radius = r8;

    v.widgets.active.bg_fill = ACCENT.linear_multiply(0.85);
    v.widgets.active.weak_bg_fill = ACCENT.linear_multiply(0.85);
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, ACCENT_HOT);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, egui::Color32::WHITE);
    v.widgets.active.corner_radius = r8;

    v.widgets.open.bg_fill = SURFACE_2;
    v.widgets.open.weak_bg_fill = SURFACE_2;
    v.widgets.open.bg_stroke = egui::Stroke::new(1.0, BORDER);
    v.widgets.open.fg_stroke = egui::Stroke::new(1.0, TEXT);
    v.widgets.open.corner_radius = r8;

    ctx.set_global_style(style);
    ctx.set_visuals(v);
}
