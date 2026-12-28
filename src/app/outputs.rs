use super::helpers::write_atomic;
use super::state::ShinyApp;
use shiny_counter::server::CounterServer;
use shiny_counter::storage;
use std::time::{Duration, Instant};

impl ShinyApp {
    pub(super) fn flush_save(&mut self) {
        if !self.dirty {
            return;
        }
        if self.last_save.elapsed() < Duration::from_millis(750) {
            return;
        }
        if let Err(e) = storage::save(&self.config) {
            self.status = format!("{}: {e}", self.s().save_failed);
            return;
        }
        self.dirty = false;
        self.last_save = Instant::now();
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
                self.active_counter_is_armed(),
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
        if let Err(e) = write_atomic(&path, content.as_bytes()) {
            self.status = format!("{}: {e}", self.s().file_output_error);
        }
    }

    pub(super) fn ensure_server(&mut self) {
        if !self.config.server_enabled {
            if self.server.is_some() {
                self.server = None;
            }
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
        self.server = None;
        match CounterServer::start(self.config.server_port) {
            Ok(s) => {
                self.server_error = None;
                s.update(
                    self.active().total_count(),
                    self.active().name.clone(),
                    self.active_counter_is_armed(),
                    self.config.server_styled,
                );
                self.server = Some(s);
            }
            Err(e) => {
                self.server_error = Some(e.to_string());
                self.config.server_enabled = false;
            }
        }
    }
}
