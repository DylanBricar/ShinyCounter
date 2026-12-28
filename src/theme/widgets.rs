use super::{ACCENT, BG, BORDER, SURFACE, SURFACE_2, TEXT, TEXT_DIM};
use eframe::egui;

pub fn card<R>(ui: &mut egui::Ui, inner: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::NONE
        .fill(SURFACE)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(14))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            inner(ui)
        })
        .inner
}

/// Dimmed caption in front of a control.
pub fn field_label(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.label(egui::RichText::new(text).color(TEXT_DIM).small())
}

/// Static label on a coloured background.
pub fn pill(ui: &mut egui::Ui, label: &str, bg: egui::Color32) {
    pill_inner(ui, label, bg, false);
}

pub fn pill_dot(ui: &mut egui::Ui, label: &str, bg: egui::Color32) {
    pill_inner(ui, label, bg, true);
}

fn pill_inner(ui: &mut egui::Ui, label: &str, bg: egui::Color32, with_dot: bool) {
    let font_id = egui::FontId::proportional(12.0);
    let text_color = contrast_text(bg);
    let text_w = ui.fonts_mut(|f| {
        f.layout_no_wrap(label.to_string(), font_id.clone(), text_color)
            .size()
            .x
    });
    let dot_w = if with_dot { 14.0 } else { 0.0 };
    let h = 22.0;
    let pad_x = 12.0;
    let w = (text_w + dot_w + pad_x * 2.0).ceil();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    name_widget(&response, egui::Role::Label, label);
    ui.painter().rect_filled(rect, h * 0.5, bg);
    ui.painter().rect_stroke(
        rect,
        h * 0.5,
        egui::Stroke::new(1.0, bg.linear_multiply(0.7)),
        egui::StrokeKind::Inside,
    );
    let mut x = rect.left() + pad_x;
    if with_dot {
        let dot_center = egui::pos2(x + 4.0, rect.center().y);
        ui.painter().circle_filled(dot_center, 4.0, text_color);
        x += 12.0;
    }
    ui.painter().text(
        egui::pos2(x, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font_id,
        text_color,
    );
}

/// WCAG relative luminance.
fn luminance(color: egui::Color32) -> f32 {
    let linear = egui::Rgba::from(color.to_opaque());
    0.2126 * linear.r() + 0.7152 * linear.g() + 0.0722 * linear.b()
}

/// Black or white, whichever contrasts more with `bg`: at least 4.5:1 on any
/// colour, including an accent picked by the user.
fn contrast_text(bg: egui::Color32) -> egui::Color32 {
    // The luminance at which both reach the same contrast ratio.
    const BALANCE: f32 = 0.179;
    if luminance(bg) > BALANCE {
        egui::Color32::BLACK
    } else {
        egui::Color32::WHITE
    }
}

/// Accessible name for a widget that has no readable text of its own.
pub fn name_widget(response: &egui::Response, kind: egui::Role, name: &str) {
    let enabled = response.enabled();
    response.widget_info(|| egui::WidgetInfo::labeled(kind, enabled, name));
}

/// Have screen readers read this text again when it changes.
pub fn announce_changes(response: &egui::Response, urgency: egui::accesskit::Live) {
    response
        .ctx
        .accesskit_node_builder(response.id, |node| node.set_live(urgency));
}

/// Our buttons set their own stroke, which hides egui's focus styling.
fn finish_button(ui: &egui::Ui, response: egui::Response) -> egui::Response {
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.expand(2.0),
            egui::CornerRadius::same(11),
            egui::Stroke::new(2.0, TEXT),
            egui::StrokeKind::Outside,
        );
    }
    response
}

/// Main action of an area, on a coloured background.
pub fn colored_button(ui: &mut egui::Ui, label: &str, fill: egui::Color32) -> egui::Response {
    let text = egui::RichText::new(label)
        .color(contrast_text(fill))
        .size(15.0)
        .strong();
    let button = egui::Button::new(text)
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, fill))
        .corner_radius(egui::CornerRadius::same(10))
        .min_size(egui::vec2(0.0, 36.0));
    let response = ui.add(button);
    finish_button(ui, response)
}

pub fn ghost_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let text = egui::RichText::new(label).color(TEXT).size(14.0);
    let button = egui::Button::new(text)
        .fill(SURFACE_2)
        .stroke(egui::Stroke::new(1.0, BORDER))
        .corner_radius(egui::CornerRadius::same(10))
        .min_size(egui::vec2(0.0, 32.0));
    let response = ui.add(button);
    finish_button(ui, response)
}

/// Part of a zone tab: the zone itself, or its delete button.
pub fn zone_tab(
    ui: &mut egui::Ui,
    label: &str,
    name: &str,
    color: egui::Color32,
    selected: bool,
) -> egui::Response {
    let stroke = if selected {
        egui::Stroke::new(1.5, color)
    } else {
        egui::Stroke::new(1.0, BORDER)
    };
    let button = egui::Button::new(egui::RichText::new(label).color(color).size(12.0))
        .fill(SURFACE_2)
        .stroke(stroke)
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(28.0, 28.0));
    let response = ui.add(button);
    let enabled = response.enabled();
    response
        .widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, selected, name));
    finish_button(ui, response)
}

/// Small square button showing `glyph`. `name` says what it does, in the
/// tooltip and to screen readers.
pub fn icon_button(
    ui: &mut egui::Ui,
    glyph: &str,
    name: &str,
    fg: egui::Color32,
) -> egui::Response {
    let text = egui::RichText::new(glyph).color(fg).strong().size(16.0);
    let button = egui::Button::new(text)
        .fill(BG)
        .stroke(egui::Stroke::new(1.0, fg.linear_multiply(0.55)))
        .corner_radius(egui::CornerRadius::same(8))
        .min_size(egui::vec2(32.0, 30.0));
    let response = ui.add(button).on_hover_text(name);
    name_widget(&response, egui::Role::Button, name);
    finish_button(ui, response)
}

/// Round "i" that explains the control next to it on hover or keyboard focus.
pub fn info_icon(ui: &mut egui::Ui, tip: &str) {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(20.0, 20.0),
        egui::Sense::focusable_noninteractive(),
    );
    name_widget(&response, egui::Role::Label, tip);
    let active = response.hovered() || response.has_focus();
    let ring = if active { ACCENT } else { TEXT_DIM };
    ui.painter().circle(
        rect.center(),
        8.5,
        SURFACE_2,
        egui::Stroke::new(if active { 2.0 } else { 1.0 }, ring),
    );
    ui.painter().text(
        rect.center() + egui::vec2(0.0, 0.5),
        egui::Align2::CENTER_CENTER,
        "i",
        egui::FontId::proportional(12.0),
        TEXT,
    );
    if response.has_focus() {
        response.show_tooltip_text(tip);
    } else {
        response.on_hover_text(tip);
    }
}

/// Dialog above a dimmed window: it keeps the keyboard focus inside, and Esc
/// or a click outside asks to close it. Returns `true` when that happens.
pub fn modal(
    ctx: &egui::Context,
    id: &str,
    width: f32,
    content: impl FnOnce(&mut egui::Ui),
) -> bool {
    egui::Modal::new(egui::Id::unique(id))
        .backdrop_color(egui::Color32::from_black_alpha(180))
        .frame(
            egui::Frame::NONE
                .fill(SURFACE)
                .stroke(egui::Stroke::new(1.0, BORDER))
                .corner_radius(egui::CornerRadius::same(14))
                .inner_margin(egui::Margin::same(20)),
        )
        .show(ctx, |ui| {
            ui.set_width(width);
            content(ui);
        })
        .should_close()
}

pub fn modal_title(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).size(17.0).strong().color(TEXT));
}

pub fn modal_text(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(13.5).color(TEXT_DIM));
}

/// Row of dialog buttons, first one on the right.
pub fn modal_actions(ui: &mut egui::Ui, buttons: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(16.0);
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), buttons);
    });
}

/// Draw a stylised Pokéball at the given center.
pub fn paint_pokeball(painter: &egui::Painter, center: egui::Pos2, radius: f32) {
    use std::f32::consts::PI;
    let red = egui::Color32::from_rgb(232, 65, 65);
    let white = egui::Color32::from_rgb(248, 248, 248);
    let black = egui::Color32::from_rgb(20, 20, 20);

    // Bottom half (white background)
    painter.circle_filled(center, radius, white);

    // Top half (red) - polygon approximating the upper half.
    let n = 40;
    let mut pts: Vec<egui::Pos2> = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let angle = PI + PI * t; // pi -> 2pi  (top half in screen coords)
        pts.push(egui::pos2(
            center.x + radius * angle.cos(),
            center.y + radius * angle.sin(),
        ));
    }
    painter.add(egui::Shape::convex_polygon(pts, red, egui::Stroke::NONE));

    // Equatorial black band - slightly inset so it sits inside the circle.
    let band_half_w = radius * 0.97;
    let band_h = (radius * 0.20).max(2.0);
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(center.x - band_half_w, center.y - band_h * 0.5),
            egui::pos2(center.x + band_half_w, center.y + band_h * 0.5),
        ),
        0.0,
        black,
    );

    // Outer ring
    painter.circle_stroke(center, radius, egui::Stroke::new(1.4, black));

    // Central button
    let btn_r = radius * 0.32;
    painter.circle_filled(center, btn_r, white);
    painter.circle_stroke(center, btn_r, egui::Stroke::new(1.4, black));
    painter.circle_stroke(center, btn_r * 0.45, egui::Stroke::new(1.0, black));
}

#[cfg(test)]
mod tests {
    use super::super::{BAD, GOOD, SHINY, WARN};
    use super::*;

    fn contrast(a: egui::Color32, b: egui::Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_is_readable_on_any_accent() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(15) {
                for b in (0..=255).step_by(15) {
                    let bg = egui::Color32::from_rgb(r, g, b);
                    assert!(contrast(bg, contrast_text(bg)) >= 4.5, "{bg:?}");
                }
            }
        }
    }

    #[test]
    fn fixed_text_colors_are_readable_on_every_surface() {
        for surface in [BG, SURFACE, SURFACE_2] {
            for text in [TEXT, TEXT_DIM, SHINY, GOOD, WARN, BAD] {
                assert!(contrast(surface, text) >= 4.5, "{text:?} on {surface:?}");
            }
        }
    }
}
