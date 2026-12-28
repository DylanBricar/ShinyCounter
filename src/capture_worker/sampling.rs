use super::{GroupConfig, Notify, SampleEvent, Shared, WorkerConfig};
use crate::capture::{capture_for_sampling, SamplingFrame};
use crate::counter::CounterEvent;
use crate::types::{CaptureSource, Color};
use std::sync::{atomic::Ordering, Arc};
use std::thread;
use std::time::{Duration, Instant};

/// How long a failing source is retried before watching stops. A display
/// change, a lock screen or a window being recreated recovers well within it.
const CAPTURE_RETRY_FOR: Duration = Duration::from_secs(30);
const CAPTURE_RETRY_EVERY: Duration = Duration::from_millis(500);

/// Tracks consecutive capture failures.
#[derive(Default)]
pub(super) struct Outage {
    since: Option<Instant>,
}

impl Outage {
    /// Returns the event to report for a failure at `now`, if any.
    pub(super) fn on_failure(&mut self, now: Instant, message: String) -> Option<SampleEvent> {
        match self.since {
            None => {
                self.since = Some(now);
                Some(SampleEvent::CaptureInterrupted(message))
            }
            Some(since) if now.duration_since(since) >= CAPTURE_RETRY_FOR => {
                Some(SampleEvent::CaptureError(message))
            }
            Some(_) => None,
        }
    }

    pub(super) fn on_success(&mut self) -> Option<SampleEvent> {
        self.since.take().map(|_| SampleEvent::CaptureResumed)
    }
}

/// Capture one frame per tick, shared by every group and dropped right after
/// sampling, so memory stays at one frame whatever the interval or group count.
pub(super) fn worker_loop(shared: Arc<Shared>, source: CaptureSource, notify: Notify) {
    let report = |event: SampleEvent| {
        shared.runtime.lock().events.push(event);
        notify();
    };
    let mut outage = Outage::default();

    while shared.alive.load(Ordering::Relaxed) {
        let (cfg, revision) = {
            let versioned = shared.config.lock();
            (versioned.value.clone(), versioned.revision)
        };
        let interval = Duration::from_millis(cfg.interval_ms.max(1));

        let mut points = cfg
            .groups
            .iter()
            .flat_map(|group| group.pickers.iter().map(|&(x, y, _)| (x, y)))
            .peekable();
        if points.peek().is_none() {
            thread::park_timeout(interval);
            continue;
        }

        let started = Instant::now();
        let frame = match capture_for_sampling(&source, points) {
            Ok(frame) => frame,
            Err(e) => {
                match outage.on_failure(started, format!("{e:#}")) {
                    Some(event @ SampleEvent::CaptureError(_)) => {
                        shared.alive.store(false, Ordering::Relaxed);
                        report(event);
                    }
                    Some(event) => report(event),
                    None => {}
                }
                thread::park_timeout(CAPTURE_RETRY_EVERY);
                continue;
            }
        };
        if let Some(event) = outage.on_success() {
            report(event);
        }

        let samples: Vec<_> = cfg.groups.iter().map(|g| sample_group(&frame, g)).collect();
        drop(frame);

        match commit_samples(&shared, &cfg, revision, samples) {
            Commit::Stale => continue,
            Commit::Quiet => {}
            Commit::Events => notify(),
        }
        thread::park_timeout(interval.saturating_sub(started.elapsed()));
    }
}

fn sample_group(frame: &SamplingFrame, group: &GroupConfig) -> Vec<Option<Color>> {
    group
        .pickers
        .iter()
        .map(|&(x, y, _)| frame.color_at(x, y))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Commit {
    /// The settings changed since the frame was captured: nothing was applied.
    Stale,
    Quiet,
    Events,
}

/// Apply one frame's samples. Holding the config lock while the runtime state
/// changes makes the revision check atomic with edits from the UI, so a frame
/// read with old coordinates or before a manual count is dropped.
pub(super) fn commit_samples(
    shared: &Shared,
    cfg: &WorkerConfig,
    revision: u64,
    samples: Vec<Vec<Option<Color>>>,
) -> Commit {
    let versioned = shared.config.lock();
    if versioned.revision != revision {
        return Commit::Stale;
    }
    let mut runtime = shared.runtime.lock();
    let before = runtime.events.len();
    for (gi, (group, sampled)) in cfg.groups.iter().zip(samples).enumerate() {
        // A picker outside the source says nothing about the encounter screen:
        // the group neither counts nor re-arms.
        let complete: Option<Vec<Color>> = sampled.iter().copied().collect();
        runtime.live_samples[gi] = sampled;
        let Some(colors) = complete else {
            continue;
        };
        let targets: Vec<Color> = group.pickers.iter().map(|&(_, _, t)| t).collect();
        let mut count = runtime.counts[gi];
        let event = runtime.counters[gi].tick(&colors, &targets, cfg.tolerance, &mut count);
        runtime.counts[gi] = count;
        match event {
            CounterEvent::Incremented => runtime.events.push(SampleEvent::Incremented {
                group_idx: gi,
                new_count: count,
            }),
            CounterEvent::Armed => runtime.events.push(SampleEvent::Armed { group_idx: gi }),
            CounterEvent::None => {}
        }
    }
    if runtime.events.len() == before {
        Commit::Quiet
    } else {
        Commit::Events
    }
}
