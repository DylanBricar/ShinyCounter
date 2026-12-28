use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{
    card, colored_button, ghost_button, info_icon, pill, pill_dot, BAD, GOOD, TEXT, TEXT_DIM, WARN,
};
use eframe::egui;
use shiny_counter::types::{PickerPoint, MAX_PICKERS};

impl ShinyApp {
    pub(super) fn render_counter_card(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(2.0);
                let n_groups = self.active().groups.len();
                let label = if n_groups > 1 {
                    let gi = self.active().active_group_index;
                    format!("{} — Zone {}", self.s().encounters, gi + 1)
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
                let count = self.active().active_group().count;
                ui.label(
                    egui::RichText::new(format!("{count}"))
                        .color(TEXT)
                        .size(84.0)
                        .strong(),
                );
                ui.add_space(4.0);
                ui.vertical_centered(|ui| {
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() - 110.0).max(0.0) * 0.5);
                        if self.active_counter_is_armed() {
                            pill_dot(ui, self.s().armed, GOOD, GOOD);
                        } else {
                            pill_dot(ui, self.s().locked, WARN, WARN);
                        }
                        info_icon(ui, self.s().info_armed);
                    });
                });
            });

            ui.add_space(18.0);
            ui.vertical_centered_justified(|ui| {
                let (label, fill, stroke) = if self.running {
                    (self.s().stop_watching, BAD, BAD.linear_multiply(1.2))
                } else {
                    (self.s().start_watching, GOOD, GOOD.linear_multiply(1.2))
                };
                if colored_button(ui, label, fill, stroke).clicked() {
                    if self.running {
                        let capture_error = self.stop_capture_worker_and_reconcile();
                        self.running = false;
                        self.close_session();
                        // Drop the live sample so the per-row "match/differ" border
                        // colour returns to neutral once watching has been stopped.
                        self.last_sample.clear();
                        if capture_error.is_none() {
                            self.status = self.s().paused.into();
                        }
                    } else {
                        self.running = true;
                        self.open_session();
                        self.status = format!(
                            "{} {:.2}s",
                            self.s().watching_msg,
                            self.active().interval_ms as f32 / 1000.0
                        );
                    }
                    self.mark_dirty();
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let w = ui.available_width();
                ui.spacing_mut().item_spacing.x = 8.0;
                let bw = (w - 16.0) / 3.0;
                if ui
                    .add_sized([bw, 36.0], egui::Button::new("-1").corner_radius(10))
                    .clicked()
                {
                    let gi = self.active().active_group_index;
                    let c = self.active().active_group().count.saturating_sub(1);
                    self.active_mut().active_group_mut().count = c;
                    self.active_mut().count = self.active().total_count();
                    if let Some(w) = &self.capture_worker {
                        w.set_count(gi, c);
                    }
                    self.mark_dirty();
                    self.broadcast_state();
                }
                if ui
                    .add_sized([bw, 36.0], egui::Button::new("+1").corner_radius(10))
                    .clicked()
                {
                    let gi = self.active().active_group_index;
                    let c = self.active().active_group().count.saturating_add(1);
                    self.active_mut().active_group_mut().count = c;
                    self.active_mut().count = self.active().total_count();
                    if let Some(w) = &self.capture_worker {
                        w.set_count(gi, c);
                    }
                    self.mark_dirty();
                    self.broadcast_state();
                }
                if ui
                    .add_sized(
                        [bw, 36.0],
                        egui::Button::new(self.s().reset).corner_radius(10),
                    )
                    .clicked()
                {
                    self.pending_confirm = PendingConfirm::ResetCounter;
                }
            });
            ui.add_space(6.0);
            ui.vertical_centered_justified(|ui| {
                if ghost_button(ui, self.s().rearm).clicked() {
                    self.active_counter_reset();
                    self.status = self.s().manual_rearm.into();
                }
            });
        });
    }

    pub(super) fn render_pickers_card(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let accent = self.accent32();
        card(ui, |ui| {
            // Zone tabs
            self.render_zone_tabs(ui, accent);
            ui.add_space(6.0);

            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(self.s().color_pickers)
                        .size(15.0)
                        .strong(),
                );
                pill(
                    ui,
                    &format!(
                        "{}/{}",
                        self.active().active_group().pickers.len(),
                        MAX_PICKERS
                    ),
                    accent,
                    accent,
                );
                ui.add_space(6.0);
                let acc = self.accent32();
                if colored_button(ui, self.s().pick_on_screen, acc, acc).clicked() {
                    self.begin_pick(ctx);
                }
                info_icon(ui, self.s().info_pick);
                let can_add = self.active().active_group().pickers.len() < MAX_PICKERS;
                ui.add_enabled_ui(can_add, |ui| {
                    if ghost_button(ui, self.s().add_slot).clicked() {
                        self.active_mut()
                            .active_group_mut()
                            .pickers
                            .push(PickerPoint::default());
                        let i = self.active().active_group().pickers.len() - 1;
                        self.hex_buf.insert(i, "#000000".into());
                        self.mark_dirty();
                    }
                });
            });
            ui.add_space(6.0);
            // Source selector
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new(self.s().source).color(TEXT_DIM).small());
                info_icon(ui, self.s().info_source);
                self.render_source_combo(ui);
            });

            ui.add_space(10.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let n = self.active().active_group().pickers.len();
                    for i in 0..n {
                        let live_i = self.last_sample.get(i).copied();
                        self.render_picker_row(ui, i, live_i);
                    }
                });
        });
    }
}
