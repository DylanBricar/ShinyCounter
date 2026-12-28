use super::state::{PendingConfirm, ShinyApp};
use crate::theme::{
    card, field_label, ghost_button, icon_button, info_icon, paint_pokeball, pill, BAD, GOOD,
    SHINY, TEXT,
};
use eframe::egui;
use shiny_counter::i18n::Lang;
use shiny_counter::types::{Color, Preset};
use shiny_counter::update::{self, UpdateStatus};

impl ShinyApp {
    pub(super) fn render_header(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let (logo_rect, _) =
                    ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                paint_pokeball(ui.painter(), logo_rect.center(), 12.5);
                ui.label(
                    egui::RichText::new(self.s().app_title)
                        .size(20.0)
                        .strong()
                        .color(TEXT),
                );
                ui.add_space(14.0);
                ui.separator();
                ui.add_space(6.0);
                self.render_preset_controls(ui);
                let settings_lbl = if self.show_settings {
                    self.s().hide_settings
                } else {
                    self.s().settings
                };
                if ghost_button(ui, settings_lbl).clicked() {
                    self.show_settings = !self.show_settings;
                }
            });

            if self.show_settings {
                ui.add_space(10.0);
                ui.separator();
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| self.render_preset_settings(ui));
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| self.render_update_settings(ui));
            }
        });
    }

    fn render_preset_controls(&mut self, ui: &mut egui::Ui) {
        let label = field_label(ui, self.s().preset);
        let mut selected_idx = self.active_idx();
        let n_presets = self.config.presets.len() as f32;
        egui::ComboBox::from_id_salt("preset_combo")
            .width(240.0)
            .height((n_presets * 32.0 + 16.0).clamp(60.0, 480.0))
            .selected_text(
                egui::RichText::new(&self.active().name)
                    .color(TEXT)
                    .strong(),
            )
            .truncate()
            .show_ui(ui, |ui| {
                ui.set_min_width(240.0);
                for (i, p) in self.config.presets.iter().enumerate() {
                    ui.selectable_value(&mut selected_idx, i, &p.name);
                }
            })
            .response
            .labelled_by(label.id);
        if selected_idx != self.active_idx() {
            self.switch_preset(selected_idx);
        }
        if self.config.presets.len() > 1
            && icon_button(ui, "x", self.s().delete_preset, BAD).clicked()
        {
            self.pending_confirm = PendingConfirm::DeletePreset;
        }
        if ghost_button(ui, self.s().new).clicked() {
            let name = format!("{} {}", self.s().preset, self.config.presets.len() + 1);
            self.add_preset(Preset::new(name));
        }
        if ghost_button(ui, self.s().duplicate).clicked() {
            let mut copy = self.active().duplicate_for_new_hunt();
            copy.name = format!("{} ({})", copy.name, self.s().copy_suffix);
            self.add_preset(copy);
        }
    }

    pub(super) fn add_preset(&mut self, preset: Preset) {
        self.config.presets.push(preset);
        self.switch_preset(self.config.presets.len() - 1);
    }

    fn render_preset_settings(&mut self, ui: &mut egui::Ui) {
        let label = field_label(ui, self.s().rename);
        let current = self.active().name.clone();
        let edit = ui
            .add(
                egui::TextEdit::singleline(&mut self.rename_buf)
                    .desired_width(200.0)
                    .margin(egui::Margin::symmetric(10, 10))
                    .font(egui::TextStyle::Button)
                    .hint_text(current),
            )
            .labelled_by(label.id);
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ghost_button(ui, self.s().apply).clicked() || entered {
            self.rename_active_preset();
        }
        ui.separator();
        self.render_language(ui);
        ui.separator();
        self.render_accent(ui);
        ui.separator();
        if ghost_button(ui, self.s().refresh).clicked() {
            self.refresh_sources();
        }
    }

    pub(super) fn rename_active_preset(&mut self) {
        let name = self.rename_buf.trim().to_string();
        if name.is_empty() {
            self.rename_buf = self.active().name.clone();
            return;
        }
        self.active_mut().name = name;
        self.mark_dirty();
    }

    fn render_language(&mut self, ui: &mut egui::Ui) {
        let label = field_label(ui, self.s().language);
        let mut lang = self.config.language;
        egui::ComboBox::from_id_salt("lang_combo")
            .width(140.0)
            .selected_text(lang.label())
            .show_ui(ui, |ui| {
                for l in Lang::all() {
                    ui.selectable_value(&mut lang, *l, l.label());
                }
            })
            .response
            .labelled_by(label.id);
        if lang != self.config.language {
            self.config.language = lang;
            self.mark_dirty();
        }
    }

    fn render_accent(&mut self, ui: &mut egui::Ui) {
        field_label(ui, self.s().accent_color);
        info_icon(ui, self.s().info_accent);
        let current = self.accent();
        let mut rgb = [current.r, current.g, current.b];
        if ui.color_edit_button_srgb(&mut rgb).changed() {
            let [r, g, b] = rgb;
            self.active_mut().accent_color = Some(Color::new(r, g, b));
            self.mark_dirty();
        }
        if ghost_button(ui, self.s().use_os_accent).clicked() {
            self.active_mut().accent_color = None;
            self.mark_dirty();
        }
    }

    fn render_update_settings(&mut self, ui: &mut egui::Ui) {
        let mut auto = self.config.auto_download_updates;
        if ui
            .checkbox(&mut auto, self.s().update_auto_download)
            .changed()
        {
            self.config.auto_download_updates = auto;
            self.mark_dirty();
        }
        info_icon(ui, self.s().info_auto_update);
        ui.separator();
        if ghost_button(ui, self.s().update_check).clicked() {
            update::spawn_check(self.update_channel.clone());
        }
        let s = self.s();
        match self.update_channel.status() {
            UpdateStatus::Checking => {
                field_label(ui, s.update_checking);
            }
            UpdateStatus::UpToDate { current } => {
                pill(ui, &format!("{} (v{current})", s.update_uptodate), GOOD);
            }
            UpdateStatus::Available(info) => {
                pill(ui, &format!("v{}", info.latest_version), SHINY);
            }
            UpdateStatus::Downloading { percent, .. } => {
                pill(ui, &format!("{} {percent}%", s.update_downloading), SHINY);
            }
            UpdateStatus::Downloaded { info, .. } => {
                pill(
                    ui,
                    &format!("{} v{}", s.update_downloaded_title, info.latest_version),
                    GOOD,
                );
            }
            UpdateStatus::Error(e) => {
                ui.colored_label(BAD, format!("{}: {e}", s.update_error));
            }
            UpdateStatus::Idle => {}
        }
    }
}
