use super::state::{remove_picker_group, PendingConfirm, ShinyApp};
use crate::theme::{
    colored_button, ghost_button, modal, modal_actions, modal_text, modal_title, BAD,
};
use eframe::egui;
use shiny_counter::types::MIN_PICKERS;

impl ShinyApp {
    pub(super) fn render_confirm_modal(&mut self, ctx: &egui::Context) {
        let s = self.s();
        let (title, message, action) = match self.pending_confirm {
            PendingConfirm::None => return,
            PendingConfirm::ResetCounter => {
                (s.confirm_reset_title, s.confirm_reset_msg, s.action_reset)
            }
            PendingConfirm::DeletePreset => (
                s.confirm_delete_preset_title,
                s.confirm_delete_preset_msg,
                s.action_delete,
            ),
            PendingConfirm::ClearHistory => (
                s.confirm_clear_history_title,
                s.confirm_clear_history_msg,
                s.action_clear,
            ),
            PendingConfirm::ClearLog => (
                s.confirm_clear_log_title,
                s.confirm_clear_log_msg,
                s.action_clear,
            ),
            PendingConfirm::DeleteGroup(_) => (
                s.confirm_delete_group_title,
                s.confirm_delete_group_msg,
                s.action_delete,
            ),
            PendingConfirm::DeletePicker(_) => (
                s.confirm_delete_picker_title,
                s.confirm_delete_picker_msg,
                s.action_delete,
            ),
        };

        let mut confirmed = false;
        let mut cancelled = false;
        let dismissed = modal(ctx, "confirm_modal", 440.0, |ui| {
            modal_title(ui, title);
            modal_text(ui, message);
            modal_actions(ui, |ui| {
                confirmed = colored_button(ui, action, BAD).clicked();
                let cancel = ghost_button(ui, s.cancel);
                // Enter must not delete anything by reflex.
                if ui.memory(|m| m.focused()).is_none() {
                    cancel.request_focus();
                }
                cancelled = cancel.clicked();
            });
        });
        if confirmed {
            self.apply_confirmed();
        }
        if confirmed || cancelled || dismissed {
            self.pending_confirm = PendingConfirm::None;
        }
    }

    pub(super) fn apply_confirmed(&mut self) {
        match self.pending_confirm {
            PendingConfirm::None => {}
            PendingConfirm::ResetCounter => self.reset_active_preset(),
            PendingConfirm::DeletePreset => self.delete_active_preset(),
            PendingConfirm::ClearHistory => self.clear_history(),
            PendingConfirm::ClearLog => {
                self.config.log.clear();
                self.mark_dirty();
            }
            PendingConfirm::DeleteGroup(index) => {
                if remove_picker_group(self.active_mut(), index) {
                    self.sync_removed_group(index);
                    self.show_active_zone();
                    self.broadcast_state();
                }
            }
            PendingConfirm::DeletePicker(index) => self.delete_picker(index),
        }
    }

    fn reset_active_preset(&mut self) {
        self.leave_active_preset();
        let preset = self.active_mut();
        for group in &mut preset.groups {
            group.count = 0;
            group.sessions.clear();
            group.armed = true;
        }
        preset.count = 0;
        self.enter_active_preset();
    }

    fn delete_active_preset(&mut self) {
        if self.config.presets.len() < 2 {
            return;
        }
        self.leave_active_preset();
        let index = self.active_idx();
        self.config.presets.remove(index);
        self.config.active_preset_index = index.saturating_sub(1);
        self.enter_active_preset();
    }

    fn clear_history(&mut self) {
        for group in &mut self.active_mut().groups {
            group.sessions.clear();
        }
        if self.running {
            self.open_session();
        }
        self.forget_expanded_sessions();
        self.mark_dirty();
    }

    fn delete_picker(&mut self, index: usize) {
        let pickers = &mut self.active_mut().active_group_mut().pickers;
        if pickers.len() <= MIN_PICKERS || index >= pickers.len() {
            return;
        }
        pickers.remove(index);
        self.last_sample.clear();
        self.sync_hex_buf();
        self.mark_dirty();
    }
}
