use super::{SampleEvent, Shared, WorkerConfig};
use crate::capture::capture_for_sampling;
use crate::counter::CounterEvent;
use crate::types::{CaptureSource, Color};
use std::sync::{atomic::Ordering, Arc};
use std::thread;
use std::time::{Duration, Instant};

pub(super) fn worker_loop(shared: Arc<Shared>, source: CaptureSource) {
    while shared.alive.load(Ordering::Relaxed) {
        let (cfg, revision) = {
            let versioned = shared.config.lock();
            (versioned.value.clone(), versioned.revision)
        };
        let interval = Duration::from_millis(cfg.interval_ms.max(1));

        // Skip tick if no group has any pickers configured.
        let has_pickers = cfg.groups.iter().any(|g| !g.pickers.is_empty());
        if !has_pickers {
            thread::park_timeout(interval);
            continue;
        }

        let t0 = Instant::now();

        // Single capture shared across all groups this tick. Supported monitor
        // sources are cropped to the configured pickers' bounding rectangle.
        let frame = match capture_for_sampling(
            &source,
            cfg.groups
                .iter()
                .flat_map(|group| group.pickers.iter().map(|&(x, y, _)| (x, y))),
        ) {
            Ok(frame) => frame,
            Err(e) => {
                shared
                    .runtime
                    .lock()
                    .events
                    .push(SampleEvent::CaptureError(e.to_string()));
                shared.alive.store(false, Ordering::Relaxed);
                break;
            }
        };

        let mut sampled_groups = Vec::with_capacity(cfg.groups.len());

        for group in &cfg.groups {
            if group.pickers.is_empty() {
                sampled_groups.push(None);
                continue;
            }

            let mut samples = Vec::with_capacity(group.pickers.len());
            let mut targets = Vec::with_capacity(group.pickers.len());
            let mut oob = false;

            for &(x, y, target) in &group.pickers {
                match frame.color_at(x, y) {
                    Some(c) => {
                        samples.push(c);
                        targets.push(target);
                    }
                    None => {
                        oob = true;
                        break;
                    }
                }
            }

            if oob {
                sampled_groups.push(None);
                continue;
            }
            sampled_groups.push(Some((samples, targets)));
        }

        // frame drops here — immediately freed before the sleep.
        drop(frame);

        // Reject a frame captured against stale coordinates/tolerance or before
        // a manual counter edit. Holding the config lock while committing the
        // runtime state makes that validation atomic with UI-side changes.
        if !commit_samples(&shared, &cfg, revision, sampled_groups) {
            continue;
        }

        let elapsed = t0.elapsed();
        if elapsed < interval {
            thread::park_timeout(interval - elapsed);
        }
    }
}

pub(super) fn commit_samples(
    shared: &Shared,
    cfg: &WorkerConfig,
    revision: u64,
    sampled_groups: Vec<Option<(Vec<Color>, Vec<Color>)>>,
) -> bool {
    let versioned = shared.config.lock();
    if versioned.revision != revision {
        return false;
    }
    let mut runtime = shared.runtime.lock();
    for (gi, sampled) in sampled_groups.into_iter().enumerate() {
        let Some((samples, targets)) = sampled else {
            continue;
        };
        if gi >= runtime.counts.len()
            || gi >= runtime.counters.len()
            || gi >= runtime.live_samples.len()
        {
            continue;
        }

        let mut count = runtime.counts[gi];
        let event = runtime.counters[gi].tick(&samples, &targets, cfg.tolerance, &mut count);
        runtime.counts[gi] = count;
        runtime.live_samples[gi] = samples;

        match event {
            CounterEvent::Incremented => runtime.events.push(SampleEvent::Incremented {
                group_idx: gi,
                new_count: count,
            }),
            CounterEvent::Armed => runtime.events.push(SampleEvent::Armed { group_idx: gi }),
            CounterEvent::None => {}
        }
    }
    true
}
