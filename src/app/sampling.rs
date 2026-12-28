use super::state::ShinyApp;
use eframe::egui;
use shiny_counter::capture_worker::{CaptureWorker, GroupConfig, SampleEvent, WorkerConfig};
use std::time::Duration;

pub(super) fn partition_capture_errors(
    events: Vec<SampleEvent>,
) -> (Vec<SampleEvent>, Option<String>) {
    let mut error = None;
    let events = events
        .into_iter()
        .filter_map(|event| match event {
            SampleEvent::CaptureError(message) => {
                error = Some(message);
                None
            }
            other => Some(other),
        })
        .collect();
    (events, error)
}

impl ShinyApp {
    /// Atomically replace worker configuration and counts after a preset or
    /// group-topology change, invalidating any sample captured beforehand.
    pub(super) fn sync_counters(&mut self) {
        let config = self.make_worker_config();
        let counts: Vec<u32> = self.active().groups.iter().map(|g| g.count).collect();
        let error = self
            .capture_worker
            .as_ref()
            .and_then(|worker| worker.replace_config(config, &counts).err());
        if let Some(error) = error {
            self.handle_worker_config_error(error);
        }
        self.worker_preset_index = self.active_idx();
    }

    pub(super) fn sync_added_group(&mut self, group_idx: usize) {
        let config = self.make_worker_config();
        let counts: Vec<u32> = self.active().groups.iter().map(|g| g.count).collect();
        let error = self
            .capture_worker
            .as_ref()
            .and_then(|worker| worker.insert_group(group_idx, config, &counts).err());
        if let Some(error) = error {
            self.handle_worker_config_error(error);
        }
        self.worker_preset_index = self.active_idx();
    }

    pub(super) fn sync_removed_group(&mut self, group_idx: usize) {
        let config = self.make_worker_config();
        let counts: Vec<u32> = self.active().groups.iter().map(|g| g.count).collect();
        let error = self
            .capture_worker
            .as_ref()
            .and_then(|worker| worker.remove_group(group_idx, config, &counts).err());
        if let Some(error) = error {
            self.handle_worker_config_error(error);
        }
        self.worker_preset_index = self.active_idx();
    }

    /// Whether the active group's counter is armed (delegates to worker).
    pub(super) fn active_counter_is_armed(&self) -> bool {
        let gi = self.active().active_group_index;
        self.capture_worker
            .as_ref()
            .map(|w| w.is_armed(gi))
            .unwrap_or(true)
    }

    /// Reset the active group's counter state (delegates to worker).
    pub(super) fn active_counter_reset(&mut self) {
        let gi = self.active().active_group_index;
        if let Some(w) = &self.capture_worker {
            w.reset_counter(gi);
        }
    }

    /// Reset all groups' counter states (delegates to worker).
    pub(super) fn reset_all_counters(&mut self) {
        if let Some(w) = &self.capture_worker {
            w.reset_counters();
        }
    }

    fn handle_worker_config_error(&mut self, error: std::io::Error) {
        self.stop_capture_worker_and_reconcile();
        self.running = false;
        self.close_all_sessions();
        self.last_sample.clear();
        self.status = format!("{}: {error}", self.s().capture_error);
        self.mark_dirty();
    }

    /// Build a WorkerConfig from the active preset's current state.
    fn make_worker_config(&self) -> WorkerConfig {
        let preset = self.active();
        WorkerConfig {
            groups: preset
                .groups
                .iter()
                .map(|g| GroupConfig {
                    pickers: g.pickers.iter().map(|p| (p.x, p.y, p.target)).collect(),
                })
                .collect(),
            tolerance: preset.tolerance,
            interval_ms: preset.interval_ms.max(1),
        }
    }

    /// Ensure the background sampler worker is running, pointed at the current
    /// source, and has an up-to-date config. Replaces the worker on source change.
    /// Reseeds counts and drains stale events on preset switch.
    pub(super) fn ensure_capture_worker(&mut self) {
        let current_preset = self.active_idx();
        let preset_changed = current_preset != self.worker_preset_index;

        let source_changed = self
            .capture_worker
            .as_ref()
            .map(|w| w.source_changed(&self.config.capture))
            .unwrap_or(false);
        if preset_changed || source_changed {
            self.stop_capture_worker_and_reconcile();
            if !self.running {
                return;
            }
        }
        let needs_new = self.capture_worker.is_none();

        let counts: Vec<u32> = self.active().groups.iter().map(|g| g.count).collect();

        if needs_new {
            let cfg = self.make_worker_config();
            match CaptureWorker::start(self.config.capture.clone(), cfg, &counts) {
                Ok(worker) => {
                    self.capture_worker = Some(worker);
                    self.worker_preset_index = current_preset;
                    self.worker_config_dirty = false;
                }
                Err(error) => {
                    self.running = false;
                    self.close_all_sessions();
                    self.status = format!("{}: {error}", self.s().capture_error);
                    self.mark_dirty();
                }
            }
        } else if let Some(w) = &self.capture_worker {
            if preset_changed {
                let error = w.replace_config(self.make_worker_config(), &counts).err();
                if let Some(error) = error {
                    self.handle_worker_config_error(error);
                } else {
                    self.worker_preset_index = current_preset;
                    self.worker_config_dirty = false;
                }
            } else if self.worker_config_dirty {
                if let Err(error) = w.update_config(self.make_worker_config()) {
                    self.handle_worker_config_error(error);
                } else {
                    self.worker_config_dirty = false;
                }
            }
        }
    }

    /// Drain events from the worker and apply them to app state.
    /// This is the only place counters/counts are mutated from UI side.
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        if !self.running {
            // Kill the worker when not sampling — avoids continuous screen capture
            // and the spinning cursor on macOS.
            if self.capture_worker.is_some() {
                self.stop_capture_worker_and_reconcile();
                self.last_sample.clear();
            }
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }

        // Start/keep the worker only while actively sampling.
        self.ensure_capture_worker();

        // Repaint frequently enough to drain events without perceptible lag.
        ctx.request_repaint_after(Duration::from_millis(16));

        // Update live_sample for active group display.
        if let Some(w) = &self.capture_worker {
            let gi = self.active().active_group_index;
            self.last_sample = w.live_samples(gi);
        }

        // Drain events produced by the worker thread.
        let events = self
            .capture_worker
            .as_ref()
            .map(|w| w.drain_events())
            .unwrap_or_default();

        let (mut any_incremented, capture_error) = self.apply_sample_events(events);
        if let Some(error) = capture_error {
            let trailing_events = self
                .capture_worker
                .take()
                .map(CaptureWorker::shutdown)
                .unwrap_or_default();
            let (trailing_incremented, trailing_error) = self.apply_sample_events(trailing_events);
            any_incremented |= trailing_incremented;
            self.running = false;
            self.close_all_sessions();
            self.last_sample.clear();
            self.status = format!(
                "{}: {}",
                self.s().capture_error,
                trailing_error.unwrap_or(error)
            );
            self.mark_dirty();
        }

        self.push_server_state();
        if any_incremented {
            self.write_output_file();
        }
    }

    fn apply_sample_events(&mut self, events: Vec<SampleEvent>) -> (bool, Option<String>) {
        let (events, capture_error) = partition_capture_errors(events);
        let mut any_incremented = false;
        for evt in events {
            match evt {
                SampleEvent::Incremented {
                    group_idx: gi,
                    new_count: count,
                } => {
                    if gi >= self.active().groups.len() {
                        continue;
                    }
                    // Sync persisted count from worker.
                    self.active_mut().groups[gi].count = count;
                    self.active_mut().count = self.active().total_count();
                    let gi_str = if self.active().groups.len() > 1 {
                        format!(" (Zone {})", gi + 1)
                    } else {
                        String::new()
                    };
                    self.status = format!("{} {count}{gi_str}", self.s().match_count);
                    self.record_hit_group(gi, count);
                    self.mark_dirty();
                    any_incremented = true;
                }
                SampleEvent::Armed { group_idx: gi } => {
                    if gi == self.active().active_group_index {
                        self.status = self.s().rearmed.into();
                    }
                }
                SampleEvent::CaptureError(_) => {}
            }
        }
        (any_incremented, capture_error)
    }

    pub(super) fn stop_capture_worker_and_reconcile(&mut self) -> Option<String> {
        let events = self
            .capture_worker
            .take()
            .map(CaptureWorker::shutdown)
            .unwrap_or_default();
        let (any_incremented, capture_error) = self.apply_sample_events(events);
        if let Some(error) = &capture_error {
            self.running = false;
            self.close_all_sessions();
            self.status = format!("{}: {error}", self.s().capture_error);
            self.mark_dirty();
        }
        self.push_server_state();
        if any_incremented {
            self.write_output_file();
        }
        capture_error
    }
}
