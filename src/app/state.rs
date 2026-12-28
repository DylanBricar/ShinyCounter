use super::helpers::{format_local_now, show_error_dialog};
use super::sessions::close_open_sessions_from_previous_run;
use crate::theme;
use eframe::egui;
use image::RgbaImage;
use shiny_counter::capture::{capture, list_sources, SourceInfo};
use shiny_counter::capture_worker::CaptureWorker;
use shiny_counter::i18n;
use shiny_counter::os_accent;
use shiny_counter::server::CounterServer;
use shiny_counter::storage::{LoadOutcome, LoadWarning};
use shiny_counter::types::{Color, Config, LogEntry, PickerPoint, Preset, MAX_PICKERS};
use shiny_counter::update::{self, UpdateChannel};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone)]
pub(super) struct PickClick {
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) color: Color,
}

pub(super) struct PickSession {
    pub(super) image: RgbaImage,
    pub(super) texture: egui::TextureHandle,
    pub(super) clicks: Vec<Option<PickClick>>,
    pub(super) current: usize,
}

pub(super) enum Mode {
    Idle,
    Picking(PickSession),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PendingConfirm {
    None,
    ResetCounter,
    DeletePreset,
    ClearHistory,
    ClearLog,
    DeleteGroup(usize),
    DeletePicker(usize),
}

pub struct ShinyApp {
    pub(super) config: Config,
    /// One CounterState per PickerGroup in the active preset.
    /// Rebuilt whenever the active preset or its group count changes.
    /// Background capture thread — always running when sampling is active.
    /// Replaced when the capture source changes.
    pub(super) capture_worker: Option<CaptureWorker>,
    pub(super) running: bool,
    pub(super) last_sample: Vec<Option<Color>>,
    pub(super) status: String,
    pub(super) server: Option<CounterServer>,
    pub(super) server_error: Option<String>,
    pub(super) next_server_try_at: Instant,
    pub(super) sources: Vec<SourceInfo>,
    pub(super) sources_refreshed_at: Instant,
    pub(super) mode: Mode,
    pub(super) rename_buf: String,
    pub(super) output_buf: String,
    pub(super) note_buf: String,
    pub(super) hex_buf: HashMap<usize, String>,
    pub(super) dirty: bool,
    /// True when UI data that can affect the sampler changed. This avoids
    /// rebuilding nested picker vectors on every 16 ms repaint.
    pub(super) worker_config_dirty: bool,
    /// Where the config is saved; `None` when saving is off.
    pub(super) save_path: Option<PathBuf>,
    pub(super) load_warning: Option<LoadWarning>,
    pub(super) save_error: Option<String>,
    pub(super) next_save_at: Instant,
    pub(super) theme_installed: bool,
    pub(super) show_settings: bool,
    pub(super) show_history: bool,
    pub(super) pending_confirm: PendingConfirm,
    pub(super) os_accent: Color,
    pub(super) journal_page: usize,
    pub(super) expanded_sessions: HashSet<usize>,
    pub(super) session_pages: HashMap<usize, usize>,
    pub(super) update_channel: UpdateChannel,
    pub(super) update_prompt_dismissed_for: Option<String>,
    pub(super) update_auto_opened_for: Option<String>,
    /// Set to `true` when an auto-download was kicked off (setting enabled).
    /// Used to suppress the "Downloading..." modal so the operation stays
    /// invisible until the asset is fully on disk - at which point we pop
    /// the "Download complete" modal once.
    pub(super) update_auto_initiated: bool,
}

pub(super) fn remove_picker_group(preset: &mut Preset, group_idx: usize) -> bool {
    if preset.groups.len() <= 1 || group_idx >= preset.groups.len() {
        return false;
    }
    let old_active = preset.active_group_index;
    preset.groups.remove(group_idx);
    preset.active_group_index = if old_active > group_idx {
        old_active - 1
    } else if old_active == group_idx {
        group_idx.saturating_sub(1)
    } else {
        old_active
    }
    .min(preset.groups.len().saturating_sub(1));
    preset.count = preset.total_count();
    true
}

/// The screenshot as a texture, reduced when it exceeds what the GPU accepts
/// (egui aborts on a larger one). Colours are still read from the original.
fn preview_image(image: &RgbaImage, max_side: usize) -> egui::ColorImage {
    let max_side = u32::try_from(max_side).unwrap_or(u32::MAX);
    if image.width() <= max_side && image.height() <= max_side {
        let size = [image.width() as usize, image.height() as usize];
        return egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
    }
    let ratio = f64::from(max_side) / f64::from(image.width().max(image.height()));
    let side = |length: u32| ((f64::from(length) * ratio) as u32).clamp(1, max_side);
    let reduced = image::imageops::thumbnail(image, side(image.width()), side(image.height()));
    let size = [reduced.width() as usize, reduced.height() as usize];
    egui::ColorImage::from_rgba_unmultiplied(size, reduced.as_raw())
}

impl ShinyApp {
    pub fn new(loaded: LoadOutcome) -> Self {
        let mut app = Self::with_config(loaded);
        app.sources = list_sources();
        app.os_accent = os_accent::detect();
        update::spawn_check(app.update_channel.clone());
        // The overlay server starts on the first frame and gets the count then.
        app.write_output_file();
        app
    }

    /// The app without its links to the outside: no source list, no network.
    pub(super) fn with_config(loaded: LoadOutcome) -> Self {
        let LoadOutcome {
            config,
            warning,
            save_path,
        } = loaded;
        let mut app = Self {
            status: i18n::strings(config.language).ready.into(),
            rename_buf: String::new(),
            output_buf: String::new(),
            save_path,
            load_warning: warning,
            save_error: None,
            config,
            capture_worker: None,
            running: false,
            last_sample: Vec::new(),
            server: None,
            server_error: None,
            next_server_try_at: Instant::now(),
            sources: Vec::new(),
            sources_refreshed_at: Instant::now(),
            mode: Mode::Idle,
            note_buf: String::new(),
            hex_buf: HashMap::new(),
            dirty: false,
            worker_config_dirty: true,
            next_save_at: Instant::now(),
            theme_installed: false,
            show_settings: false,
            show_history: false,
            pending_confirm: PendingConfirm::None,
            os_accent: os_accent::fallback(),
            journal_page: 0,
            expanded_sessions: HashSet::new(),
            session_pages: HashMap::new(),
            update_channel: UpdateChannel::new(),
            update_prompt_dismissed_for: None,
            update_auto_opened_for: None,
            update_auto_initiated: false,
        };
        // Replace a damaged file now, or every launch would set it aside again.
        app.dirty = app.load_warning.is_some();
        // Close any leftover open sessions from a previous run.
        if close_open_sessions_from_previous_run(&mut app.config) {
            app.mark_dirty();
        }
        app.rename_buf = app.active().name.clone();
        app.sync_output_buf();
        app.sync_hex_buf();
        app
    }

    pub(super) fn s(&self) -> &'static i18n::Strings {
        i18n::strings(self.config.language)
    }

    pub(super) fn active_idx(&self) -> usize {
        self.config
            .active_preset_index
            .min(self.config.presets.len().saturating_sub(1))
    }

    pub(super) fn active(&self) -> &Preset {
        &self.config.presets[self.active_idx()]
    }

    pub(super) fn active_mut(&mut self) -> &mut Preset {
        let i = self.active_idx();
        &mut self.config.presets[i]
    }

    pub(super) fn sync_hex_buf(&mut self) {
        let snapshot: Vec<(usize, String)> = self
            .active()
            .active_group()
            .pickers
            .iter()
            .enumerate()
            .map(|(i, p)| (i, p.target.to_hex()))
            .collect();
        self.hex_buf.clear();
        for (i, hex) in snapshot {
            self.hex_buf.insert(i, hex);
        }
    }

    pub(super) fn mark_dirty(&mut self) {
        self.dirty = true;
        self.worker_config_dirty = true;
    }

    pub(super) fn accent(&self) -> Color {
        self.active().accent_color.unwrap_or(self.os_accent)
    }

    pub(super) fn accent32(&self) -> egui::Color32 {
        let c = self.accent();
        egui::Color32::from_rgb(c.r, c.g, c.b)
    }

    pub(super) fn add_log(&mut self, note: String) {
        let entry = LogEntry {
            timestamp: format_local_now(self.config.language),
            preset_name: self.active().name.clone(),
            count_at_event: self.active().total_count(),
            note,
        };
        self.config.log.insert(0, entry);
        if self.config.log.len() > 500 {
            self.config.log.truncate(500);
        }
        self.mark_dirty();
    }

    pub(super) fn begin_pick(&mut self, ctx: &egui::Context) {
        match capture(&self.config.capture) {
            Ok(img) => {
                let texture = ctx.load_texture(
                    "pick_capture",
                    preview_image(&img, ctx.input(|i| i.max_texture_side)),
                    egui::TextureOptions::LINEAR,
                );
                let n = self.active().active_group().pickers.len();
                self.mode = Mode::Picking(PickSession {
                    image: img,
                    texture,
                    clicks: vec![None; n],
                    current: 0,
                });
            }
            Err(e) => {
                self.status = format!("{}: {e}", self.s().capture_error);
            }
        }
    }

    pub(super) fn commit_pick(&mut self, session: PickSession) {
        let assigned: Vec<PickClick> = session.clicks.into_iter().flatten().collect();
        if assigned.is_empty() {
            self.status = self.s().pick_cancelled.into();
            return;
        }
        let count = assigned.len();
        let pickers = assigned
            .into_iter()
            .map(|click| PickerPoint {
                x: click.x,
                y: click.y,
                target: click.color,
            })
            .collect();
        self.active_mut().active_group_mut().pickers = pickers;
        self.sync_hex_buf();
        self.mark_dirty();
        self.status = format!("{} {count} / {MAX_PICKERS}", self.s().picks_applied);
    }

    pub(super) fn refresh_sources(&mut self) {
        self.sources = list_sources();
        self.sources_refreshed_at = Instant::now();
    }

    pub(super) fn forget_expanded_sessions(&mut self) {
        self.expanded_sessions.clear();
        self.session_pages.clear();
    }

    pub(super) fn refresh_sources_if_stale(&mut self) {
        if self.sources_refreshed_at.elapsed() > Duration::from_secs(2) {
            self.refresh_sources();
        }
    }
}

impl eframe::App for ShinyApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.theme_installed {
            theme::install(ctx);
            self.theme_installed = true;
        }
        // Apply the active preset's accent every frame so changes propagate
        // immediately to stock egui widgets.
        theme::apply_accent(ctx, self.accent32());
        self.ensure_server();
        self.tick(ctx);
        // Here rather than in `ui`, which does not run while minimized.
        self.flush_save();
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        let central = egui::CentralPanel::default().frame(
            egui::Frame::NONE
                .fill(theme::BG)
                .inner_margin(egui::Margin::same(18)),
        );

        match std::mem::replace(&mut self.mode, Mode::Idle) {
            Mode::Idle => {
                central.show(ui, |ui| self.render_idle(&ctx, ui));
            }
            Mode::Picking(session) => {
                let session = self.render_picking(&ctx, ui, central, session);
                if let Some(s) = session {
                    self.mode = Mode::Picking(s);
                }
            }
        }
        self.render_confirm_modal(&ctx);
        self.render_update_modal(&ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.stop_capture_worker_and_reconcile();
        self.close_session();
        if !self.save_now() {
            let message = self.storage_notice().unwrap_or_default();
            show_error_dialog(&message);
        }
    }
}

#[cfg(test)]
mod tests;
