use super::helpers::short_str;
use super::state::ShinyApp;
use crate::theme::{announce_changes, BAD, GOOD, TEXT, TEXT_DIM};
use eframe::egui::{self, accesskit::Live};
use shiny_counter::capture::SourceInfo;
use shiny_counter::types::CaptureSource;

impl ShinyApp {
    pub(super) fn render_idle(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        // Reserved first, so the scrolling content never pushes it off screen.
        egui::Panel::bottom("status_bar")
            .frame(egui::Frame::NONE)
            .show_separator_line(false)
            .show(ui, |ui| self.render_status_bar(ui));
        self.render_header(ui);
        ui.add_space(12.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = ui.available_width();
                let body_h: f32 = 460.0;
                ui.horizontal_top(|ui| {
                    let left_w = (avail_w * 0.34).clamp(300.0, 440.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(left_w, body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.render_counter_card(ui),
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), body_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| self.render_pickers_card(ctx, ui),
                    );
                });

                ui.add_space(12.0);
                self.render_bottom(ui);
                ui.add_space(8.0);
                self.render_history(ui);
            });
    }

    fn source_label(&self, info: &SourceInfo) -> String {
        let s = self.s();
        match &info.source {
            CaptureSource::Monitor { index, name } => {
                let (width, height) = info.size;
                format!(
                    "[{} {}] {name} - {width}x{height}",
                    s.source_monitor,
                    index + 1
                )
            }
            CaptureSource::Window { title, app, .. } => {
                format!("[{}] {app} - {}", s.source_window, short_str(title, 60))
            }
        }
    }

    fn selected_source_label(&self) -> String {
        let s = self.s();
        match &self.config.capture {
            CaptureSource::Monitor { index, .. } => format!("{} {}", s.source_monitor, index + 1),
            CaptureSource::Window { app, title, .. } => {
                let name = if app.trim().is_empty() { title } else { app };
                format!("{}: {}", s.source_window, short_str(name, 22))
            }
        }
    }

    pub(super) fn render_source_combo(&mut self, ui: &mut egui::Ui, label: egui::Id) {
        let mut chosen: Option<CaptureSource> = None;
        egui::ComboBox::from_id_salt("source_combo")
            .width(220.0)
            .height(360.0)
            .selected_text(egui::RichText::new(self.selected_source_label()).color(TEXT))
            .show_ui(ui, |ui| {
                // Listing every window is slow: only do it for an open list.
                self.refresh_sources_if_stale();
                ui.set_min_width(360.0);
                ui.label(
                    egui::RichText::new(self.s().source_picker)
                        .color(TEXT_DIM)
                        .small(),
                );
                ui.separator();
                for info in &self.sources {
                    let selected = info.source.same_as(&self.config.capture);
                    if ui
                        .selectable_label(selected, self.source_label(info))
                        .clicked()
                    {
                        chosen = Some(info.source.clone());
                    }
                }
            })
            .response
            .labelled_by(label);
        if let Some(source) = chosen {
            // The sampler notices the change on the next tick.
            self.config.capture = source;
            self.mark_dirty();
        }
    }

    fn render_status_bar(&self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        if let Some(notice) = self.storage_notice() {
            let label = ui.colored_label(BAD, notice);
            announce_changes(&label, Live::Assertive);
        }
        ui.horizontal_wrapped(|ui| {
            let dot = if self.running { GOOD } else { TEXT_DIM };
            let (rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            ui.painter().circle_filled(rect.center(), 4.0, dot);
            let label = ui.label(egui::RichText::new(&self.status).color(TEXT_DIM).italics());
            announce_changes(&label, Live::Polite);
        });
    }
}
