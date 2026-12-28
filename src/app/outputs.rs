use super::helpers::write_text_file;
use super::state::ShinyApp;
use shiny_counter::server::CounterServer;
use shiny_counter::storage::{self, LoadWarning};
use std::time::{Duration, Instant};

const SAVE_EVERY: Duration = Duration::from_millis(750);
/// A full disk or a lost network drive will not recover in milliseconds.
const SAVE_RETRY_EVERY: Duration = Duration::from_secs(5);
/// The program holding the port may close at any time.
const SERVER_RETRY_EVERY: Duration = Duration::from_secs(5);

impl ShinyApp {
    pub(super) fn flush_save(&mut self) {
        if !self.dirty || Instant::now() < self.next_save_at {
            return;
        }
        let saved = self.save_now();
        self.dirty = !saved;
        self.next_save_at = Instant::now() + if saved { SAVE_EVERY } else { SAVE_RETRY_EVERY };
    }

    /// Returns false when the data is still only in memory.
    pub(super) fn save_now(&mut self) -> bool {
        let Some(path) = &self.save_path else {
            // Already announced by the load warning.
            return true;
        };
        self.save_error = storage::save(&self.config, path)
            .err()
            .map(|e| format!("{e:#}"));
        self.save_error.is_none()
    }

    /// The message that must stay visible until the problem is gone.
    pub(super) fn storage_notice(&self) -> Option<String> {
        if let Some(error) = &self.save_error {
            return Some(format!("{}: {error}", self.s().save_failed));
        }
        Some(match self.load_warning.as_ref()? {
            LoadWarning::RestoredPrevious { damaged_copy } => {
                format!("{} {}", self.s().config_restored, damaged_copy.display())
            }
            LoadWarning::RestoredMissing => self.s().config_missing.into(),
            LoadWarning::StartedEmpty { damaged_copy } => {
                format!("{} {}", self.s().config_reset, damaged_copy.display())
            }
            LoadWarning::SavingDisabled { reason } => {
                format!("{} {reason}", self.s().saving_disabled)
            }
        })
    }

    /// Push the current active preset's state to the HTTP overlay server and
    /// write the plain-text output file. Call this after any mutation that
    /// changes count or switches presets.
    pub(super) fn broadcast_state(&mut self) {
        self.push_server_state();
        self.write_output_file();
    }

    /// In-memory only: refresh the HTTP server's snapshot. Cheap; safe to
    /// call on every tick. Does NOT touch disk.
    pub(super) fn push_server_state(&mut self) {
        if let Some(s) = &self.server {
            s.update(
                self.active().total_count(),
                self.active().name.clone(),
                self.active().active_group().armed,
                self.config.server_styled,
            );
        }
    }

    pub(super) fn write_output_file(&mut self) {
        let (enabled, path, count) = {
            let preset = self.active();
            (
                preset.output_file_enabled,
                preset.output_file.clone(),
                preset.total_count(),
            )
        };
        if !enabled {
            return;
        }
        let Some(path) = path else {
            return;
        };
        // Trailing newline so naive line-oriented readers (some OBS variants,
        // tail -f, etc.) treat the file as a complete record.
        let content = format!("{count}\n");
        if let Err(e) = write_text_file(&path, &content) {
            self.status = format!("{}: {e}", self.s().file_output_error);
        }
    }

    pub(super) fn ensure_server(&mut self) {
        if !self.config.server_enabled {
            self.server = None;
            self.server_error = None;
            return;
        }
        let needs_restart = self
            .server
            .as_ref()
            .map(|s| s.port != self.config.server_port)
            .unwrap_or(true);
        if !needs_restart {
            return;
        }
        if self.server_error.is_some() && Instant::now() < self.next_server_try_at {
            return;
        }
        self.server = None;
        match CounterServer::start(self.config.server_port) {
            Ok(s) => {
                self.server_error = None;
                s.update(
                    self.active().total_count(),
                    self.active().name.clone(),
                    self.active().active_group().armed,
                    self.config.server_styled,
                );
                self.server = Some(s);
            }
            Err(e) => {
                self.server_error = Some(e.to_string());
                self.next_server_try_at = Instant::now() + SERVER_RETRY_EVERY;
            }
        }
    }

    /// Why the overlay is not served, and that it is tried again.
    pub(super) fn server_notice(&self) -> Option<String> {
        let error = self.server_error.as_ref()?;
        let every = SERVER_RETRY_EVERY.as_secs();
        Some(format!("{error}. {} {every} s.", self.s().server_retry))
    }
}
