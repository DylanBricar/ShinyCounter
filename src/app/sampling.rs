use super::state::ShinyApp;
use eframe::egui;
use shiny_counter::capture_worker::{
    CaptureWorker, CounterSeed, GroupConfig, SampleEvent, WorkerConfig,
};
use shiny_counter::types::{Color, PickerGroup, Preset};
use shiny_counter::update::UpdateStatus;
use std::time::Duration;

/// The worker wakes the UI for every event, so these only pace what has no
/// event of its own: the live colours, background status and pending saves.
const REPAINT_BUSY: Duration = Duration::from_millis(100);
const REPAINT_IDLE: Duration = Duration::from_millis(500);

fn seed(group: &PickerGroup) -> CounterSeed {
    CounterSeed {
        count: group.count,
        armed: group.armed,
    }
}

/// Pickers that were never placed are left out: they would block the zone, or
/// count every black screen.
fn worker_config(preset: &Preset) -> WorkerConfig {
    let pickers = |group: &PickerGroup| {
        let placed = group.pickers.iter().filter(|p| p.is_placed());
        placed.map(|p| (p.x, p.y, p.target)).collect()
    };
    WorkerConfig {
        groups: preset
            .groups
            .iter()
            .map(|group| GroupConfig {
                pickers: pickers(group),
            })
            .collect(),
        tolerance: preset.tolerance,
        interval_ms: preset.interval_ms.max(1),
    }
}

impl ShinyApp {
    pub(super) fn start_watching(&mut self) {
        if !self
            .active()
            .groups
            .iter()
            .any(PickerGroup::has_placed_picker)
        {
            self.status = self.s().place_pickers_first.into();
            return;
        }
        self.running = true;
        self.open_session();
        self.status = format!(
            "{} {:.2}s",
            self.s().watching_msg,
            self.active().interval_ms as f32 / 1000.0
        );
        self.mark_dirty();
    }

    pub(super) fn stop_watching(&mut self) {
        let capture_error = self.stop_capture_worker_and_reconcile();
        self.running = false;
        self.close_session();
        self.last_sample.clear();
        if capture_error.is_none() {
            self.status = self.s().paused.into();
        }
        self.mark_dirty();
    }

    /// Select another preset. The worker is stopped first so its pending
    /// encounters are recorded in the preset they belong to.
    pub(super) fn switch_preset(&mut self, index: usize) {
        self.leave_active_preset();
        self.config.active_preset_index = index;
        self.enter_active_preset();
    }

    pub(super) fn leave_active_preset(&mut self) {
        if self.running {
            self.stop_capture_worker_and_reconcile();
            self.close_session();
        }
    }

    pub(super) fn enter_active_preset(&mut self) {
        self.last_sample.clear();
        self.rename_buf = self.active().name.clone();
        self.sync_output_buf();
        self.sync_hex_buf();
        self.forget_expanded_sessions();
        if self.running {
            self.open_session();
        }
        self.mark_dirty();
        self.broadcast_state();
    }

    pub(super) fn sync_added_group(&mut self, group_idx: usize) {
        let config = worker_config(self.active());
        let seed = seed(&self.active().groups[group_idx]);
        let result = self
            .capture_worker
            .as_ref()
            .map_or(Ok(()), |w| w.insert_group(group_idx, config, seed));
        if let Err(error) = result {
            self.stop_after_capture_error(error.to_string());
        }
    }

    pub(super) fn sync_removed_group(&mut self, group_idx: usize) {
        let config = worker_config(self.active());
        let result = self
            .capture_worker
            .as_ref()
            .map_or(Ok(()), |w| w.remove_group(group_idx, config));
        if let Err(error) = result {
            self.stop_after_capture_error(error.to_string());
        }
    }

    /// Set the active zone's counter by hand.
    pub(super) fn set_active_count(&mut self, count: u32) {
        self.edit_active_count(|_| count);
    }

    /// Change the active zone's counter by hand, from its latest value.
    pub(super) fn edit_active_count(&mut self, edit: impl FnOnce(u32) -> u32) {
        let gi = self.active().active_group_index;
        let (events, count) = match &self.capture_worker {
            Some(w) => w.edit_count(gi, edit),
            None => (Vec::new(), Some(edit(self.active().active_group().count))),
        };
        self.apply_manual_count(events, count);
    }

    /// `events` came before the manual change, so they are recorded first.
    pub(super) fn apply_manual_count(&mut self, events: Vec<SampleEvent>, count: Option<u32>) {
        let (_, capture_error) = self.apply_sample_events(events);
        if let Some(count) = count {
            self.active_mut().active_group_mut().count = count;
            self.active_mut().count = self.active().total_count();
        }
        if let Some(error) = capture_error {
            self.stop_after_capture_error(error);
        }
        self.mark_dirty();
        self.broadcast_state();
    }

    /// Record what the worker counted since the last tick.
    pub(super) fn apply_pending_events(&mut self) {
        let Some(worker) = &self.capture_worker else {
            return;
        };
        let events = worker.drain_events();
        let (any_incremented, capture_error) = self.apply_sample_events(events);
        if any_incremented {
            self.write_output_file();
        }
        if let Some(error) = capture_error {
            self.stop_after_capture_error(error);
        }
    }

    pub(super) fn rearm_active_counter(&mut self) {
        let gi = self.active().active_group_index;
        self.active_mut().active_group_mut().armed = true;
        if let Some(w) = &self.capture_worker {
            w.reset_counter(gi);
        }
        self.status = self.s().manual_rearm.into();
        self.mark_dirty();
        self.push_server_state();
    }

    fn stop_after_capture_error(&mut self, error: String) {
        self.running = false;
        self.stop_capture_worker_and_reconcile();
        self.close_session();
        self.last_sample.clear();
        self.status = format!("{}: {error}", self.s().capture_error);
        self.mark_dirty();
    }

    /// Keep one worker running on the current source with the current settings.
    fn ensure_capture_worker(&mut self, ctx: &egui::Context) {
        let source_changed = self
            .capture_worker
            .as_ref()
            .is_some_and(|w| w.source_changed(&self.config.capture));
        if source_changed {
            self.stop_capture_worker_and_reconcile();
            if !self.running {
                return;
            }
        }
        let config = worker_config(self.active());
        let result = match &self.capture_worker {
            Some(w) if self.worker_config_dirty => w.update_config(config),
            Some(_) => Ok(()),
            None => {
                let seeds: Vec<CounterSeed> = self.active().groups.iter().map(seed).collect();
                let ctx = ctx.clone();
                CaptureWorker::start(
                    self.config.capture.clone(),
                    config,
                    &seeds,
                    Box::new(move || ctx.request_repaint()),
                )
                .map(|worker| self.capture_worker = Some(worker))
            }
        };
        match result {
            Ok(()) => self.worker_config_dirty = false,
            Err(error) => self.stop_after_capture_error(error.to_string()),
        }
    }

    /// Drain events from the worker and apply them to app state.
    pub(super) fn tick(&mut self, ctx: &egui::Context) {
        if !self.running {
            let downloading = matches!(
                self.update_channel.status(),
                UpdateStatus::Downloading { .. }
            );
            ctx.request_repaint_after(if downloading {
                REPAINT_BUSY
            } else {
                REPAINT_IDLE
            });
            return;
        }
        self.ensure_capture_worker(ctx);
        ctx.request_repaint_after(REPAINT_BUSY);

        let Some(worker) = &self.capture_worker else {
            return;
        };
        let armed = worker.armed_states();
        let samples = worker.live_samples(self.active().active_group_index);
        self.store_live_samples(samples);
        self.store_armed_states(&armed);

        self.apply_pending_events();
        self.push_server_state();
    }

    /// Match the samples back to the rows, skipping the pickers left out.
    fn store_live_samples(&mut self, samples: Vec<Option<Color>>) {
        if samples.is_empty() {
            self.last_sample.clear();
            return;
        }
        let mut samples = samples.into_iter();
        self.last_sample = self
            .active()
            .active_group()
            .pickers
            .iter()
            .map(|p| p.is_placed().then(|| samples.next().flatten()).flatten())
            .collect();
    }

    fn store_armed_states(&mut self, armed: &[bool]) {
        for (group, &armed) in self.active_mut().groups.iter_mut().zip(armed) {
            group.armed = armed;
        }
    }

    /// Returns whether a counter changed, and the error that ended the capture.
    pub(super) fn apply_sample_events(
        &mut self,
        events: Vec<SampleEvent>,
    ) -> (bool, Option<String>) {
        let mut any_incremented = false;
        let mut capture_error = None;
        for event in events {
            match event {
                SampleEvent::Incremented {
                    group_idx,
                    new_count,
                } => {
                    self.record_encounter(group_idx, new_count);
                    any_incremented = true;
                }
                SampleEvent::Armed { group_idx } => {
                    if group_idx == self.active().active_group_index {
                        self.status = self.s().rearmed.into();
                    }
                    self.mark_dirty();
                }
                SampleEvent::CaptureInterrupted(error) => {
                    self.status = format!("{}: {error}", self.s().capture_interrupted);
                }
                SampleEvent::CaptureResumed => {
                    self.status = self.s().capture_resumed.into();
                }
                SampleEvent::CaptureError(error) => capture_error = Some(error),
            }
        }
        (any_incremented, capture_error)
    }

    fn record_encounter(&mut self, group_idx: usize, count: u32) {
        let Some(group) = self.active_mut().groups.get_mut(group_idx) else {
            return;
        };
        group.count = count;
        let zone = group.name.clone();
        self.active_mut().count = self.active().total_count();
        self.status = if self.active().groups.len() > 1 {
            format!("{} {count} ({zone})", self.s().match_count)
        } else {
            format!("{} {count}", self.s().match_count)
        };
        self.record_hit_group(group_idx, count);
        self.mark_dirty();
    }

    /// Stop the worker and record what it had already counted. Returns the
    /// error that had ended the capture, if any.
    pub(super) fn stop_capture_worker_and_reconcile(&mut self) -> Option<String> {
        let (events, armed) = self.capture_worker.take()?.shutdown();
        self.store_armed_states(&armed);
        let (any_incremented, capture_error) = self.apply_sample_events(events);
        if let Some(error) = &capture_error {
            self.running = false;
            self.close_session();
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
