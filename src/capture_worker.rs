mod runtime;
mod sampling;

use crate::counter::CounterState;
use crate::types::{CaptureSource, Color};
use parking_lot::Mutex;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};

use runtime::RuntimeState;
use sampling::worker_loop;

// ---------------------------------------------------------------------------
// Public event type — sent from worker to UI thread via the pending queue.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub enum SampleEvent {
    /// A group incremented its counter.
    Incremented { group_idx: usize, new_count: u32 },
    /// A group re-armed after being disarmed.
    Armed { group_idx: usize },
    /// The capture source failed (error message).
    CaptureError(String),
}

// ---------------------------------------------------------------------------
// Shared config pushed from the UI thread into the worker.
// ---------------------------------------------------------------------------

/// Per-group sampling config — cloned from Preset data so the worker doesn't
/// need to touch AppState directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupConfig {
    pub pickers: Vec<(i32, i32, Color)>, // (x, y, target)
}

/// All parameters the worker needs. Replaced atomically when anything changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerConfig {
    pub groups: Vec<GroupConfig>,
    pub tolerance: u8,
    pub interval_ms: u64,
}

fn validate_topology(cfg: &WorkerConfig, counts: &[u32]) -> std::io::Result<()> {
    if cfg.groups.len() != counts.len() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "capture topology has {} groups but {} counters",
                cfg.groups.len(),
                counts.len()
            ),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Shared state between worker thread and UI thread.
// ---------------------------------------------------------------------------

struct VersionedConfig {
    value: WorkerConfig,
    revision: u64,
}

struct Shared {
    /// Detection settings plus a revision used to discard in-flight samples
    /// whenever the UI changes a counter, preset, source, or picker layout.
    config: Mutex<VersionedConfig>,
    /// Counter values, state-machine state, samples, and pending events are
    /// mutated under one lock so UI edits cannot race a sampled increment.
    runtime: Mutex<RuntimeState>,
    /// Set to false to stop the worker thread.
    alive: AtomicBool,
}

// ---------------------------------------------------------------------------
// Public handle
// ---------------------------------------------------------------------------

pub struct CaptureWorker {
    shared: Arc<Shared>,
    source: CaptureSource,
    handle: Option<JoinHandle<()>>,
}

impl CaptureWorker {
    pub fn start(
        source: CaptureSource,
        cfg: WorkerConfig,
        counts: &[u32],
    ) -> std::io::Result<Self> {
        validate_topology(&cfg, counts)?;
        let shared = Arc::new(Shared {
            config: Mutex::new(VersionedConfig {
                value: cfg,
                revision: 0,
            }),
            runtime: Mutex::new(RuntimeState::new(counts)),
            alive: AtomicBool::new(true),
        });

        let shared_clone = Arc::clone(&shared);
        let source_clone = source.clone();

        let handle = thread::Builder::new()
            .name("shiny-sampler".into())
            .spawn(move || worker_loop(shared_clone, source_clone))?;

        Ok(Self {
            shared,
            source,
            handle: Some(handle),
        })
    }

    pub fn source_changed(&self, current: &CaptureSource) -> bool {
        !sources_equal(&self.source, current)
    }

    pub fn update_config(&self, cfg: WorkerConfig) -> std::io::Result<()> {
        let mut versioned = self.shared.config.lock();
        if versioned.value == cfg {
            return Ok(());
        }
        let n = cfg.groups.len();
        let mut runtime = self.shared.runtime.lock();
        validate_topology(&cfg, &runtime.counts)?;
        versioned.value = cfg;
        versioned.revision = versioned.revision.wrapping_add(1);
        runtime.live_samples.resize_with(n, Vec::new);
        runtime.live_samples.iter_mut().for_each(Vec::clear);
        runtime.counters.resize_with(n, CounterState::default);
        runtime.counts.resize(n, 0);
        runtime.events.retain(|event| match event {
            SampleEvent::Incremented { group_idx, .. } | SampleEvent::Armed { group_idx } => {
                *group_idx < n
            }
            SampleEvent::CaptureError(_) => true,
        });
        self.wake_worker();
        Ok(())
    }

    pub fn replace_config(&self, cfg: WorkerConfig, counts: &[u32]) -> std::io::Result<()> {
        validate_topology(&cfg, counts)?;
        let mut versioned = self.shared.config.lock();
        versioned.value = cfg;
        versioned.revision = versioned.revision.wrapping_add(1);
        self.shared.runtime.lock().replace_counts(counts);
        self.wake_worker();
        Ok(())
    }

    pub fn insert_group(
        &self,
        group_idx: usize,
        cfg: WorkerConfig,
        counts: &[u32],
    ) -> std::io::Result<()> {
        validate_topology(&cfg, counts)?;
        let mut versioned = self.shared.config.lock();
        let mut runtime = self.shared.runtime.lock();
        let old_len = versioned.value.groups.len();
        if group_idx > old_len
            || cfg.groups.len() != old_len.saturating_add(1)
            || runtime.counts.len() != old_len
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid capture group insertion",
            ));
        }
        versioned.value = cfg;
        versioned.revision = versioned.revision.wrapping_add(1);
        runtime.insert_group(group_idx, counts[group_idx]);
        self.wake_worker();
        Ok(())
    }

    pub fn remove_group(
        &self,
        group_idx: usize,
        cfg: WorkerConfig,
        counts: &[u32],
    ) -> std::io::Result<()> {
        validate_topology(&cfg, counts)?;
        let mut versioned = self.shared.config.lock();
        let mut runtime = self.shared.runtime.lock();
        let old_len = versioned.value.groups.len();
        if group_idx >= old_len
            || cfg.groups.len().saturating_add(1) != old_len
            || runtime.counts.len() != old_len
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "invalid capture group removal",
            ));
        }
        versioned.value = cfg;
        versioned.revision = versioned.revision.wrapping_add(1);
        runtime.remove_group(group_idx);
        self.wake_worker();
        Ok(())
    }

    pub fn set_counts(&self, counts: &[u32]) -> std::io::Result<()> {
        let mut versioned = self.shared.config.lock();
        validate_topology(&versioned.value, counts)?;
        versioned.revision = versioned.revision.wrapping_add(1);
        self.shared.runtime.lock().replace_counts(counts);
        self.wake_worker();
        Ok(())
    }

    pub fn reset_counters(&self) {
        self.invalidate_in_flight_sample();
        let mut runtime = self.shared.runtime.lock();
        let count = runtime.counts.len();
        runtime.replace_counts(&vec![0; count]);
    }

    pub fn reset_counter(&self, gi: usize) {
        self.invalidate_in_flight_sample();
        let mut runtime = self.shared.runtime.lock();
        if let Some(cs) = runtime.counters.get_mut(gi) {
            cs.reset();
        }
        runtime
            .events
            .retain(|event| !matches!(event, SampleEvent::Armed { group_idx } if *group_idx == gi));
    }

    pub fn set_count(&self, gi: usize, value: u32) {
        self.invalidate_in_flight_sample();
        self.shared.runtime.lock().set_count(gi, value);
    }

    pub fn drain_events(&self) -> Vec<SampleEvent> {
        std::mem::take(&mut self.shared.runtime.lock().events)
    }

    pub fn live_samples(&self, gi: usize) -> Vec<Color> {
        self.shared
            .runtime
            .lock()
            .live_samples
            .get(gi)
            .cloned()
            .unwrap_or_default()
    }

    pub fn is_armed(&self, gi: usize) -> bool {
        self.shared
            .runtime
            .lock()
            .counters
            .get(gi)
            .map(|c| c.is_armed())
            .unwrap_or(true)
    }

    pub fn count(&self, gi: usize) -> u32 {
        self.shared
            .runtime
            .lock()
            .counts
            .get(gi)
            .copied()
            .unwrap_or(0)
    }

    pub fn shutdown(mut self) -> Vec<SampleEvent> {
        self.stop_and_join();
        std::mem::take(&mut self.shared.runtime.lock().events)
    }

    fn invalidate_in_flight_sample(&self) {
        let mut versioned = self.shared.config.lock();
        versioned.revision = versioned.revision.wrapping_add(1);
        self.wake_worker();
    }

    fn wake_worker(&self) {
        if let Some(handle) = &self.handle {
            handle.thread().unpark();
        }
    }

    fn stop_and_join(&mut self) {
        self.shared.alive.store(false, Ordering::Relaxed);
        self.wake_worker();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for CaptureWorker {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

// ---------------------------------------------------------------------------
// Worker loop
//
// Strategy: where the platform exposes compatible pixel coordinates, capture
// the smallest monitor region containing every picker ONCE per tick. Window
// and macOS Retina capture remain full-frame for correctness. The image never
// leaves this thread — no Arc sharing, no memory accumulation.
//
// Peak memory = 1 frame at a time, regardless of interval or group count.
// ---------------------------------------------------------------------------

fn sources_equal(a: &CaptureSource, b: &CaptureSource) -> bool {
    match (a, b) {
        (CaptureSource::Monitor { index: i1 }, CaptureSource::Monitor { index: i2 }) => i1 == i2,
        (CaptureSource::Window { id: id1, .. }, CaptureSource::Window { id: id2, .. }) => {
            id1 == id2
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
