use super::helpers::{epoch_now, format_local_now};
use super::sessions::open_group_session;
use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{ghost_button, zone_tab, BAD, TEXT_DIM};
use eframe::egui;
use shiny_counter::types::{PickerGroup, MAX_GROUPS};

impl ShinyApp {
    pub(super) fn render_zone_tabs(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        let active = self.active().active_group_index;
        let zones: Vec<String> = self
            .active()
            .groups
            .iter()
            .map(|g| format!("{}  {}", g.name, g.count))
            .collect();
        let can_remove = zones.len() > 1;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (gi, label) in zones.iter().enumerate() {
                let selected = gi == active;
                let color = if selected { accent } else { TEXT_DIM };
                if zone_tab(ui, label, label, color, selected).clicked() && !selected {
                    self.select_zone(gi);
                }
                if can_remove {
                    let name = format!("{} ({label})", self.s().delete_zone);
                    if zone_tab(ui, "×", &name, BAD, selected)
                        .on_hover_text(self.s().delete_zone)
                        .clicked()
                    {
                        self.pending_confirm = PendingConfirm::DeleteGroup(gi);
                    }
                }
                ui.add_space(4.0);
            }
            ui.add_enabled_ui(zones.len() < MAX_GROUPS, |ui| {
                if ghost_button(ui, self.s().add_zone).clicked() {
                    self.add_zone();
                }
            });
        });
    }

    pub(super) fn select_zone(&mut self, index: usize) {
        self.active_mut().active_group_index = index;
        self.show_active_zone();
    }

    /// Refresh what the window keeps about the active zone.
    pub(super) fn show_active_zone(&mut self) {
        self.last_sample.clear();
        self.sync_hex_buf();
        self.forget_expanded_sessions();
        self.mark_dirty();
        self.push_server_state();
    }

    pub(super) fn add_zone(&mut self) {
        let label = self.s().zone;
        let groups = &self.active().groups;
        // A deleted zone leaves a gap in the numbers: reuse it, never a taken one.
        let name = (1..=groups.len() + 1)
            .map(|n| format!("{label} {n}"))
            .find(|name| groups.iter().all(|g| g.name != *name))
            .unwrap_or_else(|| label.to_string());
        let mut group = PickerGroup::new(name);
        if self.running {
            let stamp = format_local_now(self.config.language);
            open_group_session(&mut group, epoch_now(), &stamp);
        }
        let index = self.active().groups.len();
        self.active_mut().groups.push(group);
        self.sync_added_group(index);
        self.select_zone(index);
    }
}
