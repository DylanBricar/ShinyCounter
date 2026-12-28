use super::helpers::{epoch_now, format_local_now};
use super::sessions::open_group_session;
use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{ghost_button, BAD, BORDER, SURFACE_2, TEXT_DIM};
use eframe::egui;
use shiny_counter::types::{PickerGroup, MAX_GROUPS};

impl ShinyApp {
    pub(super) fn render_zone_tabs(&mut self, ui: &mut egui::Ui, accent: egui::Color32) {
        let n_groups = self.active().groups.len();
        let active_gi = self.active().active_group_index;
        let can_add = n_groups < MAX_GROUPS;
        let can_remove = n_groups > 1;

        let mut switch_to: Option<usize> = None;
        let mut add_zone = false;

        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for gi in 0..n_groups {
                let is_active = gi == active_gi;
                let group_name = self.active().groups[gi].name.clone();
                let group_count = self.active().groups[gi].count;

                let tab_fill = if is_active {
                    accent.linear_multiply(0.25)
                } else {
                    SURFACE_2
                };
                let tab_stroke = if is_active {
                    egui::Stroke::new(1.5, accent)
                } else {
                    egui::Stroke::new(1.0, BORDER)
                };

                let tab_color = if is_active { accent } else { TEXT_DIM };

                // Build the tab as a horizontal group: [name  count] [x]
                let (tab_rect, tab_resp) =
                    ui.allocate_exact_size(egui::vec2(0.0, 0.0), egui::Sense::hover());
                let _ = (tab_rect, tab_resp);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;

                    let label = egui::RichText::new(format!("{group_name}  {group_count}"))
                        .color(tab_color)
                        .size(12.0);
                    let btn = egui::Button::new(label)
                        .fill(tab_fill)
                        .stroke(tab_stroke)
                        .corner_radius(if can_remove {
                            egui::CornerRadius {
                                nw: 8,
                                ne: 0,
                                sw: 8,
                                se: 0,
                            }
                        } else {
                            egui::CornerRadius::same(8)
                        })
                        .min_size(egui::vec2(0.0, 28.0));
                    let resp = ui.add(btn);
                    if resp.clicked() && !is_active {
                        switch_to = Some(gi);
                    }

                    if can_remove {
                        let x_btn =
                            egui::Button::new(egui::RichText::new(" × ").color(BAD).size(12.0))
                                .fill(tab_fill)
                                .stroke(tab_stroke)
                                .corner_radius(egui::CornerRadius {
                                    nw: 0,
                                    ne: 8,
                                    sw: 0,
                                    se: 8,
                                })
                                .min_size(egui::vec2(0.0, 28.0));
                        let x_resp = ui.add(x_btn).on_hover_text("Supprimer cette zone");
                        if x_resp.clicked() {
                            self.pending_confirm = PendingConfirm::DeleteGroup(gi);
                        }
                    }
                });
                ui.add_space(2.0);
            }

            ui.add_enabled_ui(can_add, |ui| {
                if ghost_button(ui, "+ Zone").clicked() {
                    add_zone = true;
                }
            });
        });

        // Apply mutations after the borrow-free loop
        if let Some(gi) = switch_to {
            self.active_mut().active_group_index = gi;
            self.sync_hex_buf();
        }
        if add_zone {
            let n = self.active().groups.len();
            let mut group = PickerGroup::new(format!("Zone {}", n + 1));
            if self.running {
                let now = epoch_now();
                let stamp = format_local_now(self.config.language);
                open_group_session(&mut group, now, &stamp);
            }
            self.active_mut().groups.push(group);
            self.active_mut().active_group_index = n;
            self.sync_added_group(n);
            self.sync_hex_buf();
            self.mark_dirty();
        }
    }
}
