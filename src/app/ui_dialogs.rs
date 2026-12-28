use super::state::{remove_picker_group, PendingConfirm, ShinyApp};
use crate::theme::{colored_button, ghost_button, BAD, BORDER, SURFACE, TEXT, TEXT_DIM};
use eframe::egui;
use shiny_counter::types::MIN_PICKERS;

impl ShinyApp {
    pub(super) fn render_confirm_modal(&mut self, ctx: &egui::Context) {
        if self.pending_confirm == PendingConfirm::None {
            return;
        }
        let (title, msg, action_label) = match self.pending_confirm {
            PendingConfirm::ResetCounter => (
                self.s().confirm_reset_title,
                self.s().confirm_reset_msg,
                self.s().action_reset,
            ),
            PendingConfirm::DeletePreset => (
                self.s().confirm_delete_preset_title,
                self.s().confirm_delete_preset_msg,
                self.s().action_delete,
            ),
            PendingConfirm::ClearHistory => (
                self.s().confirm_clear_history_title,
                self.s().confirm_clear_history_msg,
                self.s().action_clear,
            ),
            PendingConfirm::DeleteGroup(_) => (
                self.s().confirm_delete_group_title,
                self.s().confirm_delete_group_msg,
                self.s().action_delete,
            ),
            PendingConfirm::DeletePicker(_) => (
                self.s().confirm_delete_picker_title,
                self.s().confirm_delete_picker_msg,
                self.s().action_delete,
            ),
            PendingConfirm::None => return,
        };

        // Dark backdrop that captures clicks so the rest of the UI is "inert".
        let backdrop_id = egui::Id::unique("modal_backdrop");
        egui::Area::new(backdrop_id)
            .order(egui::Order::Middle)
            .fixed_pos(egui::pos2(0.0, 0.0))
            .interactable(true)
            .show(ctx, |ui| {
                let screen_rect = ctx.content_rect();
                ui.painter()
                    .rect_filled(screen_rect, 0.0, egui::Color32::from_black_alpha(180));
                ui.allocate_response(screen_rect.size(), egui::Sense::click_and_drag());
            });

        // Esc dismisses
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.pending_confirm = PendingConfirm::None;
            return;
        }

        let mut confirmed = false;
        let mut cancelled = false;
        egui::Window::new(title)
            .id(egui::Id::unique("confirm_modal_window"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .title_bar(false)
            .auto_sized()
            .frame(
                egui::Frame::NONE
                    .fill(SURFACE)
                    .stroke(egui::Stroke::new(1.0, BORDER))
                    .corner_radius(egui::CornerRadius::same(14))
                    .inner_margin(egui::Margin::same(20))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 32,
                        spread: 0,
                        color: egui::Color32::from_black_alpha(180),
                    }),
            )
            .show(ctx, |ui| {
                ui.set_width(440.0);
                ui.label(egui::RichText::new(title).size(17.0).strong().color(TEXT));
                ui.add_space(8.0);
                ui.label(egui::RichText::new(msg).color(TEXT_DIM).size(13.5));
                ui.add_space(18.0);
                // Buttons aligned bottom-right within a single row.
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if colored_button(ui, action_label, BAD, BAD.linear_multiply(1.2)).clicked()
                        {
                            confirmed = true;
                        }
                        ui.add_space(8.0);
                        if ghost_button(ui, self.s().cancel).clicked() {
                            cancelled = true;
                        }
                    });
                });
            });

        if cancelled {
            self.pending_confirm = PendingConfirm::None;
            return;
        }
        if confirmed {
            match self.pending_confirm {
                PendingConfirm::ResetCounter => {
                    if self.running {
                        self.stop_capture_worker_and_reconcile();
                    }
                    for g in &mut self.active_mut().groups {
                        g.count = 0;
                        g.sessions.clear();
                    }
                    self.active_mut().count = 0;
                    self.reset_all_counters();
                    if self.running {
                        self.open_session();
                    }
                    self.expanded_sessions.clear();
                    self.session_pages.clear();
                    self.broadcast_state();
                    self.mark_dirty();
                }
                PendingConfirm::DeletePreset => {
                    if self.config.presets.len() > 1 {
                        if self.running {
                            self.stop_capture_worker_and_reconcile();
                            self.close_session();
                        }
                        let i = self.active_idx();
                        self.config.presets.remove(i);
                        self.config.active_preset_index = 0;
                        self.reset_all_counters();
                        self.sync_counters();
                        self.sync_hex_buf();
                        if self.running {
                            self.open_session();
                        }
                        self.expanded_sessions.clear();
                        self.session_pages.clear();
                        self.mark_dirty();
                        self.broadcast_state();
                    }
                }
                PendingConfirm::ClearHistory => {
                    for g in &mut self.active_mut().groups {
                        g.sessions.clear();
                    }
                    if self.running {
                        self.open_session();
                    }
                    self.expanded_sessions.clear();
                    self.session_pages.clear();
                    self.mark_dirty();
                }
                PendingConfirm::DeleteGroup(group_idx) => {
                    if remove_picker_group(self.active_mut(), group_idx) {
                        self.sync_removed_group(group_idx);
                        self.sync_hex_buf();
                        self.last_sample.clear();
                        self.mark_dirty();
                        self.broadcast_state();
                    }
                }
                PendingConfirm::DeletePicker(i) => {
                    if self.active().active_group().pickers.len() > MIN_PICKERS
                        && i < self.active().active_group().pickers.len()
                    {
                        self.active_mut().active_group_mut().pickers.remove(i);
                        self.sync_hex_buf();
                        // Drop any live samples - indexing may shift.
                        self.last_sample.clear();
                        self.mark_dirty();
                    }
                }
                PendingConfirm::None => {}
            }
            self.pending_confirm = PendingConfirm::None;
        }
    }
}
