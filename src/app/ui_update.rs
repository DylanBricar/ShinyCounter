use super::helpers::{epoch_now, format_size};
use super::state::ShinyApp;
use crate::theme::{
    colored_button, ghost_button, modal, modal_actions, modal_text, modal_title, pill, BAD, SHINY,
    TEXT_DIM,
};
use eframe::egui;
use shiny_counter::types::UpdateSnooze;
use shiny_counter::update::{self, UpdateInfo, UpdateStatus};
use std::path::PathBuf;

enum UpdateAction {
    Download,
    OpenFile(PathBuf),
    OpenPage,
    Later,
    Close,
}

fn detail(ui: &mut egui::Ui, text: String) {
    ui.label(
        egui::RichText::new(text)
            .color(TEXT_DIM)
            .monospace()
            .small(),
    );
}

impl ShinyApp {
    pub(super) fn render_update_modal(&mut self, ctx: &egui::Context) {
        let status = self.update_channel.status();
        let info = match &status {
            UpdateStatus::Available(info)
            | UpdateStatus::Downloading { info, .. }
            | UpdateStatus::Downloaded { info, .. } => info,
            _ => return,
        };
        if self.is_snoozed(&info.latest_version) || self.start_auto_download(&status) {
            return;
        }
        // The user asked for silent downloads: only the settings show progress.
        let is_silent =
            self.update_auto_initiated && matches!(status, UpdateStatus::Downloading { .. });
        let is_dismissed =
            self.update_prompt_dismissed_for.as_deref() == Some(info.latest_version.as_str());
        if is_silent || is_dismissed {
            return;
        }

        let mut action = None;
        let dismissed = modal(ctx, "update_modal", 480.0, |ui| {
            action = self.render_update_status(ui, &status);
        });
        match action {
            Some(action) => self.apply_update_action(ctx, action, info),
            None if dismissed => {
                self.update_prompt_dismissed_for = Some(info.latest_version.clone());
            }
            None => {}
        }
    }

    fn is_snoozed(&self, version: &str) -> bool {
        let now = epoch_now();
        self.config
            .update_snoozes
            .iter()
            .any(|s| s.version == version && s.until_epoch > now)
    }

    /// Returns true when a silent download was started.
    fn start_auto_download(&mut self, status: &UpdateStatus) -> bool {
        let UpdateStatus::Available(info) = status else {
            return false;
        };
        if !self.config.auto_download_updates
            || info.asset.is_none()
            || self.update_auto_opened_for.as_deref() == Some(&info.latest_version)
        {
            return false;
        }
        self.update_auto_opened_for = Some(info.latest_version.clone());
        self.update_auto_initiated = true;
        update::spawn_download(self.update_channel.clone(), info.clone());
        true
    }

    fn render_update_status(
        &self,
        ui: &mut egui::Ui,
        status: &UpdateStatus,
    ) -> Option<UpdateAction> {
        let s = self.s();
        let accent = self.accent32();
        let mut action = None;
        match status {
            UpdateStatus::Available(info) => {
                modal_title(ui, s.update_available_title);
                pill(ui, &info.release_name, SHINY);
                modal_text(ui, s.update_available_msg);
                detail(
                    ui,
                    format!("v{}  ->  v{}", info.current_version, info.latest_version),
                );
                let (label, main) = if info.asset.is_some() {
                    (s.update_download, UpdateAction::Download)
                } else {
                    ui.colored_label(BAD, s.update_no_asset);
                    (s.update_open, UpdateAction::OpenPage)
                };
                modal_actions(ui, |ui| {
                    if colored_button(ui, label, accent).clicked() {
                        action = Some(main);
                    }
                    if ghost_button(ui, s.update_later).clicked() {
                        action = Some(UpdateAction::Later);
                    }
                });
            }
            UpdateStatus::Downloading { info, percent } => {
                modal_title(ui, s.update_downloading);
                pill(ui, &info.release_name, SHINY);
                ui.add(
                    egui::ProgressBar::new(f32::from(*percent) / 100.0)
                        .show_percentage()
                        .desired_width(440.0),
                );
                if let Some(asset) = &info.asset {
                    detail(ui, format!("{}  ({})", asset.name, format_size(asset.size)));
                }
            }
            UpdateStatus::Downloaded { info, path } => {
                modal_title(ui, s.update_downloaded_title);
                pill(ui, &info.release_name, SHINY);
                modal_text(ui, s.update_downloaded_msg);
                detail(ui, path.display().to_string());
                modal_actions(ui, |ui| {
                    if colored_button(ui, s.update_open_file, accent).clicked() {
                        action = Some(UpdateAction::OpenFile(path.clone()));
                    }
                    if ghost_button(ui, s.cancel).clicked() {
                        action = Some(UpdateAction::Close);
                    }
                });
            }
            _ => {}
        }
        action
    }

    fn apply_update_action(
        &mut self,
        ctx: &egui::Context,
        action: UpdateAction,
        info: &UpdateInfo,
    ) {
        let opened = match action {
            UpdateAction::Download => {
                update::spawn_download(self.update_channel.clone(), info.clone());
                return;
            }
            UpdateAction::Later => {
                self.snooze_version(&info.latest_version);
                Ok(())
            }
            UpdateAction::Close => Ok(()),
            UpdateAction::OpenPage => update::open_release_page(info),
            UpdateAction::OpenFile(path) => update::open_path(&path).map(|()| {
                // The new version cannot replace or join a running one.
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }),
        };
        match opened {
            Ok(()) => {
                self.update_channel.set(UpdateStatus::Idle);
                self.update_auto_initiated = false;
            }
            Err(error) => {
                self.status = format!("{}: {error:#}", self.s().open_failed);
                self.update_prompt_dismissed_for = Some(info.latest_version.clone());
            }
        }
    }

    pub(super) fn snooze_version(&mut self, version: &str) {
        self.config.update_snoozes = vec![UpdateSnooze {
            version: version.to_string(),
            until_epoch: epoch_now() + update::SNOOZE_DURATION_SECS,
        }];
        self.mark_dirty();
    }
}
