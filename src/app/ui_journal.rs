use super::helpers::pager;
use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{colored_button, ghost_button, icon_button, pill, BAD, GOOD, SHINY, TEXT_DIM};
use eframe::egui;

const PAGE_SIZE: usize = 15;
const ROW_HEIGHT: f32 = 40.0;

enum EntryAction {
    Delete(usize),
    Restore(usize),
}

impl ShinyApp {
    pub(super) fn render_journal(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(self.s().journal).size(15.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!self.config.log.is_empty(), |ui| {
                    if ghost_button(ui, self.s().clear_log).clicked() {
                        self.pending_confirm = PendingConfirm::ClearLog;
                    }
                });
                if ghost_button(ui, self.s().snapshot).clicked() {
                    self.add_log(self.s().snapshot_note.into());
                }
            });
        });
        self.render_note_field(ui);
        ui.add_space(6.0);

        let total = self.config.log.len();
        let pages = total.div_ceil(PAGE_SIZE).max(1);
        self.journal_page = self.journal_page.min(pages - 1);
        let start = self.journal_page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(total);

        let mut action = None;
        egui::ScrollArea::vertical()
            .id_salt("journal_scroll")
            .max_height(PAGE_SIZE as f32 * ROW_HEIGHT)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                if total == 0 {
                    ui.label(
                        egui::RichText::new(self.s().no_entries)
                            .color(TEXT_DIM)
                            .italics(),
                    );
                }
                for i in start..end {
                    action = self.render_log_entry(ui, i).or(action.take());
                }
            });
        match action {
            Some(EntryAction::Delete(i)) => {
                self.config.log.remove(i);
                self.mark_dirty();
            }
            Some(EntryAction::Restore(i)) => self.restore_count(i),
            None => {}
        }
        self.journal_page = pager(ui, self.s(), self.journal_page, pages);
    }

    fn render_note_field(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 110.0).max(180.0);
            let hint = self.s().note_hint;
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.note_buf)
                    .desired_width(width)
                    .margin(egui::Margin::symmetric(10, 10))
                    .font(egui::TextStyle::Button)
                    .hint_text(hint),
            );
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let clicked = colored_button(ui, self.s().add_note, self.accent32()).clicked();
            if (clicked || entered) && !self.note_buf.trim().is_empty() {
                let note = std::mem::take(&mut self.note_buf);
                self.add_log(note.trim().to_string());
            }
        });
    }

    fn render_log_entry(&self, ui: &mut egui::Ui, i: usize) -> Option<EntryAction> {
        let entry = &self.config.log[i];
        let mut action = None;
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(&entry.timestamp)
                    .color(TEXT_DIM)
                    .monospace()
                    .small(),
            );
            pill(ui, &entry.preset_name, self.accent32());
            ui.label(
                egui::RichText::new(format!("#{}", entry.count_at_event))
                    .monospace()
                    .color(SHINY),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, "x", self.s().delete_entry, BAD).clicked() {
                    action = Some(EntryAction::Delete(i));
                }
                if icon_button(ui, "R", self.s().restore_count, GOOD).clicked() {
                    action = Some(EntryAction::Restore(i));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(&entry.note).truncate())
                        .on_hover_text(&entry.note);
                });
            });
        });
        action
    }

    /// Bring the preset back to a journal count. Entries hold the total of all
    /// zones, so the active zone takes the difference. The current count goes
    /// to the journal first, which makes a misclick reversible.
    pub(super) fn restore_count(&mut self, entry: usize) {
        let wanted = self.config.log[entry].count_at_event;
        self.apply_pending_events();
        let total = self.active().total_count();
        if wanted != total {
            self.add_log(self.s().restore_note.into());
            let others = total - self.active().active_group().count.min(total);
            self.set_active_count(wanted.saturating_sub(others));
        }
        self.status = format!(
            "{} {}",
            self.s().count_restored,
            self.active().total_count()
        );
    }
}
