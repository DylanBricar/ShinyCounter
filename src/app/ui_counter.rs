use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{
    card, colored_button, field_label, ghost_button, info_icon, pill, pill_dot, BAD, GOOD, TEXT,
    TEXT_DIM, WARN,
};
use eframe::egui;
use shiny_counter::types::{PickerPoint, MAX_PICKERS};

impl ShinyApp {
    pub(super) fn render_counter_card(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.vertical_centered(|ui| self.render_count(ui));
            ui.add_space(18.0);
            ui.vertical_centered_justified(|ui| {
                let (label, fill) = if self.running {
                    (self.s().stop_watching, BAD)
                } else {
                    (self.s().start_watching, GOOD)
                };
                if colored_button(ui, label, fill).clicked() {
                    if self.running {
                        self.stop_watching();
                    } else {
                        self.start_watching();
                    }
                }
            });
            ui.add_space(8.0);
            self.render_manual_count(ui);
            ui.add_space(6.0);
            ui.vertical_centered_justified(|ui| {
                if ghost_button(ui, self.s().rearm).clicked() {
                    self.rearm_active_counter();
                }
            });
        });
    }

    fn render_count(&self, ui: &mut egui::Ui) {
        let zone = self.active().active_group();
        ui.add_space(2.0);
        let label = if self.active().groups.len() > 1 {
            format!("{} - {}", self.s().encounters, zone.name)
        } else {
            self.s().encounters.to_string()
        };
        ui.label(
            egui::RichText::new(label)
                .color(TEXT_DIM)
                .size(12.0)
                .strong(),
        );
        ui.add_space(6.0);
        // A million encounters still fits on one line.
        let count = zone.count.to_string();
        let size = if count.len() > 6 { 48.0 } else { 84.0 };
        ui.label(egui::RichText::new(count).color(TEXT).size(size).strong());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space((ui.available_width() - 110.0).max(0.0) * 0.5);
            if zone.armed {
                pill_dot(ui, self.s().armed, GOOD);
            } else {
                pill_dot(ui, self.s().locked, WARN);
            }
            info_icon(ui, self.s().info_armed);
        });
    }

    fn render_manual_count(&mut self, ui: &mut egui::Ui) {
        let count = self.active().active_group().count;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.spacing_mut().button_padding.x = 4.0;
            let size = [(ui.available_width() - 16.0) / 3.0, 36.0];
            let button = |label| egui::Button::new(label).corner_radius(10);
            if ui.add_sized(size, button("-1")).clicked() {
                self.set_active_count(count.saturating_sub(1));
            }
            if ui.add_sized(size, button("+1")).clicked() {
                self.set_active_count(count.saturating_add(1));
            }
            if ui.add_sized(size, button(self.s().reset)).clicked() {
                self.pending_confirm = PendingConfirm::ResetCounter;
            }
        });
    }

    pub(super) fn render_pickers_card(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let accent = self.accent32();
        card(ui, |ui| {
            self.render_zone_tabs(ui, accent);
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(self.s().color_pickers)
                        .size(15.0)
                        .strong(),
                );
                let count = self.active().active_group().pickers.len();
                pill(ui, &format!("{count}/{MAX_PICKERS}"), accent);
                ui.add_space(6.0);
                if colored_button(ui, self.s().pick_on_screen, accent).clicked() {
                    self.begin_pick(ctx);
                }
                info_icon(ui, self.s().info_pick);
                ui.add_enabled_ui(count < MAX_PICKERS, |ui| {
                    if ghost_button(ui, self.s().add_slot).clicked() {
                        self.add_picker();
                    }
                });
            });
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let label = field_label(ui, self.s().source);
                info_icon(ui, self.s().info_source);
                self.render_source_combo(ui, label.id);
            });

            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for i in 0..self.active().active_group().pickers.len() {
                        let live = self.last_sample.get(i).copied();
                        self.render_picker_row(ui, i, live);
                    }
                });
        });
    }

    fn add_picker(&mut self) {
        let picker = PickerPoint::default();
        let pickers = &mut self.active_mut().active_group_mut().pickers;
        pickers.push(picker);
        let index = pickers.len() - 1;
        self.hex_buf.insert(index, picker.target.to_hex());
        self.mark_dirty();
    }
}
