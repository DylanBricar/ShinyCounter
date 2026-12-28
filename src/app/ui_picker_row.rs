use super::helpers::color_swatch;
use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{
    field_label, ghost_button, icon_button, name_widget, BAD, BORDER, GOOD, SURFACE_2, TEXT,
    TEXT_DIM,
};
use eframe::egui;
use shiny_counter::i18n::parse_hex;
use shiny_counter::types::{Color, PickerPoint, MIN_PICKERS};

impl ShinyApp {
    /// One picker. `live` is what it read last: `None` when nothing was
    /// sampled, `Some(None)` when it is outside the source.
    pub(super) fn render_picker_row(
        &mut self,
        ui: &mut egui::Ui,
        i: usize,
        live: Option<Option<Color>>,
    ) {
        let picker = self.active().active_group().pickers[i];
        let live = live.filter(|_| picker.is_placed());
        let matching = live
            .map(|color| color.is_some_and(|c| c.matches(picker.target, self.active().tolerance)));
        let border = match matching {
            Some(true) => GOOD,
            Some(false) => BAD,
            None => BORDER,
        };

        egui::Frame::NONE
            .fill(SURFACE_2)
            .stroke(egui::Stroke::new(1.0, border))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let badge = if matching == Some(true) {
                        GOOD
                    } else {
                        self.accent32()
                    };
                    slot_badge(ui, i, badge);
                    self.render_picker_position(ui, i, picker);
                    self.render_picker_color(ui, i, picker);
                    ui.label(
                        egui::RichText::new(picker.target.to_hex())
                            .monospace()
                            .color(TEXT_DIM)
                            .small(),
                    );
                    if !picker.is_placed() {
                        field_label(ui, self.s().to_place);
                    }
                    if let Some(color) = live {
                        ui.separator();
                        field_label(ui, self.s().live);
                        match color {
                            Some(color) => color_swatch(ui, color, 22.0),
                            None => {
                                ui.colored_label(BAD, self.s().picker_oob);
                            }
                        }
                    }
                    let can_remove = self.active().active_group().pickers.len() > MIN_PICKERS;
                    ui.add_enabled_ui(can_remove, |ui| {
                        if icon_button(ui, "x", self.s().remove_slot_tip, BAD).clicked() {
                            self.pending_confirm = PendingConfirm::DeletePicker(i);
                        }
                    });
                });
            });
        ui.add_space(6.0);
    }

    fn render_picker_position(&mut self, ui: &mut egui::Ui, i: usize, picker: PickerPoint) {
        let (mut x, mut y) = (picker.x, picker.y);
        let field = |value, prefix| {
            egui::DragValue::new(value)
                .speed(1.0)
                .range(0..=100_000)
                .prefix(prefix)
        };
        let changed = ui.add(field(&mut x, "x:")).changed() | ui.add(field(&mut y, "y:")).changed();
        if changed {
            let picker = &mut self.active_mut().active_group_mut().pickers[i];
            (picker.x, picker.y) = (x, y);
            self.mark_dirty();
        }
    }

    /// Target colour button, opening a colour picker with a hex field.
    fn render_picker_color(&mut self, ui: &mut egui::Ui, i: usize, picker: PickerPoint) {
        let target = picker.target;
        let current = egui::Color32::from_rgb(target.r, target.g, target.b);
        let button = ui.add(
            egui::Button::new("")
                .fill(current)
                .corner_radius(egui::CornerRadius::same(6))
                .min_size(egui::vec2(34.0, 30.0)),
        );
        let name = format!("{} {}: {}", self.s().target_color, i + 1, target.to_hex());
        name_widget(&button, egui::Role::Button, &name);

        let mut chosen: Option<Color> = None;
        egui::Popup::from_toggle_button_response(&button)
            .id(ui.make_persistent_id(("color_popup", i)))
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_min_width(260.0);
                ui.spacing_mut().slider_width = 200.0;
                let mut color = current;
                if egui::widgets::color_picker::color_picker_color32(
                    ui,
                    &mut color,
                    egui::widgets::color_picker::Alpha::Opaque,
                ) {
                    chosen = Some(Color::new(color.r(), color.g(), color.b()));
                }
                ui.add_space(6.0);
                ui.separator();
                ui.horizontal(|ui| {
                    chosen = self.render_hex_field(ui, i, target).or(chosen);
                    if ghost_button(ui, self.s().copy).clicked() {
                        ui.ctx().copy_text(target.to_hex());
                    }
                });
            });
        if let Some(color) = chosen.filter(|c| *c != target) {
            self.active_mut().active_group_mut().pickers[i].target = color;
            self.hex_buf.insert(i, color.to_hex());
            self.mark_dirty();
        }
    }

    fn render_hex_field(&mut self, ui: &mut egui::Ui, i: usize, target: Color) -> Option<Color> {
        let label = field_label(ui, self.s().hex_code);
        let buffer = self.hex_buf.entry(i).or_insert_with(|| target.to_hex());
        let field = ui
            .add(
                egui::TextEdit::singleline(buffer)
                    .font(egui::TextStyle::Monospace)
                    .desired_width(110.0)
                    .hint_text("#RRGGBB"),
            )
            .labelled_by(label.id);
        if !field.lost_focus() {
            return None;
        }
        let entered = parse_hex(buffer).map(|(r, g, b)| Color::new(r, g, b));
        *buffer = entered.unwrap_or(target).to_hex();
        entered
    }
}

fn slot_badge(ui: &mut egui::Ui, index: usize, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
    ui.painter().circle(
        rect.center(),
        12.0,
        SURFACE_2,
        egui::Stroke::new(2.0, color),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        index + 1,
        egui::FontId::proportional(12.5),
        TEXT,
    );
}
