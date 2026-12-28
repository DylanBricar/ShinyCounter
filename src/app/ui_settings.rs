use super::state::ShinyApp;
use crate::theme::{card, field_label, ghost_button, info_icon, BAD, TEXT, TEXT_DIM};
use eframe::egui;
use std::path::PathBuf;

fn section_title(ui: &mut egui::Ui, title: &str) {
    ui.label(egui::RichText::new(title).color(TEXT).strong());
}

fn section_gap(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
}

impl ShinyApp {
    pub(super) fn render_bottom(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| self.render_detection_settings(ui));
            section_gap(ui);
            ui.horizontal_wrapped(|ui| self.render_server_settings(ui));
            if self.config.server_enabled {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| self.render_server_address(ui));
            }
            if let Some(error) = &self.server_error {
                ui.colored_label(BAD, error);
            }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| self.render_file_output(ui));
            section_gap(ui);
            self.render_journal(ui);
        });
    }

    fn render_detection_settings(&mut self, ui: &mut egui::Ui) {
        let label = field_label(ui, self.s().interval);
        info_icon(ui, self.s().info_interval);
        let mut interval = self.active().interval_ms;
        let slider = egui::Slider::new(&mut interval, 1..=10_000)
            .suffix(" ms")
            .logarithmic(true);
        if ui.add(slider).labelled_by(label.id).changed() {
            self.active_mut().interval_ms = interval;
            self.mark_dirty();
        }
        ui.separator();
        let label = field_label(ui, self.s().tolerance);
        info_icon(ui, self.s().info_tolerance);
        let mut tolerance = self.active().tolerance;
        let slider = egui::Slider::new(&mut tolerance, 0..=128);
        if ui.add(slider).labelled_by(label.id).changed() {
            self.active_mut().tolerance = tolerance;
            self.mark_dirty();
        }
        ui.separator();
        let label = field_label(ui, self.s().preset_notes);
        let notes = egui::TextEdit::singleline(&mut self.active_mut().notes)
            .desired_width(220.0)
            .margin(egui::Margin::symmetric(10, 10))
            .font(egui::TextStyle::Button);
        if ui.add(notes).labelled_by(label.id).changed() {
            self.mark_dirty();
        }
    }

    fn render_server_settings(&mut self, ui: &mut egui::Ui) {
        section_title(ui, self.s().server_label);
        info_icon(ui, self.s().info_obs_overlay);
        let enabled_label = self.s().server_enabled;
        if ui
            .checkbox(&mut self.config.server_enabled, enabled_label)
            .changed()
        {
            self.server_error = None;
            self.mark_dirty();
        }
        let label = field_label(ui, self.s().port);
        // Applied once typed: every digit would otherwise restart the server.
        let port = egui::DragValue::new(&mut self.config.server_port)
            .range(1..=u16::MAX)
            .speed(0.0)
            .update_while_editing(false);
        if ui.add(port).labelled_by(label.id).changed() {
            self.server_error = None;
            self.mark_dirty();
        }
        let styled_label = self.s().server_styled;
        if ui
            .checkbox(&mut self.config.server_styled, styled_label)
            .changed()
        {
            self.mark_dirty();
        }
        info_icon(ui, self.s().info_server_style);
    }

    fn render_server_address(&mut self, ui: &mut egui::Ui) {
        let url = format!("http://127.0.0.1:{}/", self.config.server_port);
        ui.add(egui::Label::new(egui::RichText::new(&url).monospace()).selectable(true));
        if ghost_button(ui, self.s().copy).clicked() {
            self.status = format!("{}: {url}", self.s().copied);
            ui.ctx().copy_text(url);
        }
        ui.label(
            egui::RichText::new(self.s().add_as_obs_source)
                .color(TEXT_DIM)
                .small(),
        );
    }

    fn render_file_output(&mut self, ui: &mut egui::Ui) {
        section_title(ui, self.s().file_output);
        info_icon(ui, self.s().info_file_output);
        let mut enabled = self.active().output_file_enabled;
        if ui
            .checkbox(&mut enabled, self.s().file_output_enabled)
            .changed()
        {
            self.active_mut().output_file_enabled = enabled;
            self.mark_dirty();
            self.write_output_file();
        }
        let hint = self.s().file_output_path;
        let field = ui.add(
            egui::TextEdit::singleline(&mut self.output_buf)
                .desired_width(280.0)
                .margin(egui::Margin::symmetric(10, 10))
                .font(egui::TextStyle::Button)
                .hint_text(hint),
        );
        // Applied once typed: a half-typed path would create stray files.
        if field.lost_focus() {
            let typed = self.output_buf.trim();
            self.set_output_file((!typed.is_empty()).then(|| PathBuf::from(typed)));
        }
        if ghost_button(ui, self.s().file_output_browse).clicked() {
            if let Some(picked) = self.browse_output_file() {
                self.set_output_file(Some(picked));
            }
        }
        if self.active().output_file.is_some()
            && ghost_button(ui, self.s().file_output_clear).clicked()
        {
            self.set_output_file(None);
        }
    }

    fn browse_output_file(&self) -> Option<PathBuf> {
        let current = self.active().output_file.as_ref();
        let mut dialog = rfd::FileDialog::new()
            .set_title(self.s().file_output)
            .set_file_name("shiny_count.txt")
            .add_filter(self.s().text_file, &["txt"]);
        if let Some(parent) = current.and_then(|p| p.parent()) {
            dialog = dialog.set_directory(parent);
        }
        dialog.save_file()
    }

    pub(super) fn set_output_file(&mut self, path: Option<PathBuf>) {
        if self.active().output_file != path {
            self.active_mut().output_file = path;
            self.mark_dirty();
            self.write_output_file();
        }
        self.sync_output_buf();
    }

    pub(super) fn sync_output_buf(&mut self) {
        self.output_buf = self
            .active()
            .output_file
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
    }
}
