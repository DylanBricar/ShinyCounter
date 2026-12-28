use super::sampling::{commit_samples, Commit};
use super::*;
use std::time::{Duration, Instant};

mod hunt;

const NEW_ZONE: CounterSeed = CounterSeed {
    count: 0,
    armed: true,
};

fn seeds(counts: &[u32]) -> Vec<CounterSeed> {
    let seed = |&count| CounterSeed { count, armed: true };
    counts.iter().map(seed).collect()
}

fn test_worker(groups: Vec<GroupConfig>, counts: &[u32]) -> CaptureWorker {
    CaptureWorker {
        shared: Arc::new(Shared {
            config: Mutex::new(VersionedConfig {
                value: WorkerConfig {
                    groups,
                    tolerance: 0,
                    interval_ms: 100,
                },
                revision: 0,
            }),
            runtime: Mutex::new(RuntimeState::new(&seeds(counts))),
            alive: AtomicBool::new(true),
        }),
        source: CaptureSource::default(),
        handle: None,
    }
}

#[test]
fn a_manual_count_change_builds_on_an_encounter_not_read_yet() {
    let group = GroupConfig {
        pickers: Vec::new(),
    };
    let worker = test_worker(vec![group], &[6]);
    let encounter = SampleEvent::Incremented {
        group_idx: 0,
        new_count: 6,
    };
    worker.shared.runtime.lock().events.push(encounter);

    let (events, count) = worker.edit_count(0, |count| count + 1);

    assert_eq!(count, Some(7));
    assert!(matches!(
        events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6
        }]
    ));
    assert_eq!(worker.shared.runtime.lock().counts, vec![7]);
    assert!(worker.drain_events().is_empty());
}

#[test]
fn detection_change_preserves_committed_increment_and_disarmed_state() {
    let group = GroupConfig {
        pickers: Vec::new(),
    };
    let worker = test_worker(vec![group.clone()], &[5]);
    {
        let mut runtime = worker.shared.runtime.lock();
        let target = [Color::new(1, 2, 3)];
        let mut count = runtime.counts[0];
        runtime.counters[0].tick(&target, &target, 0, &mut count);
        runtime.counts[0] = count;
        runtime.events.push(SampleEvent::Incremented {
            group_idx: 0,
            new_count: count,
        });
    }

    worker
        .update_config(WorkerConfig {
            groups: vec![group],
            tolerance: 1,
            interval_ms: 100,
        })
        .expect("unchanged topology should be accepted");

    let runtime = worker.shared.runtime.lock();
    assert_eq!(runtime.counts, vec![6]);
    assert!(!runtime.counters[0].is_armed());
    assert!(matches!(
        runtime.events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6
        }]
    ));
}

#[test]
fn manual_rearm_preserves_an_already_committed_increment() {
    let worker = test_worker(
        vec![GroupConfig {
            pickers: Vec::new(),
        }],
        &[6],
    );
    worker
        .shared
        .runtime
        .lock()
        .events
        .push(SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6,
        });

    worker.reset_counter(0);

    let runtime = worker.shared.runtime.lock();
    assert_eq!(runtime.counts, vec![6]);
    assert!(matches!(
        runtime.events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6
        }]
    ));
}

#[test]
fn stale_sample_cannot_overwrite_a_manual_count() {
    let group = GroupConfig {
        pickers: vec![(0, 0, Color::new(1, 2, 3))],
    };
    let worker = test_worker(vec![group.clone()], &[5]);
    let stale_revision = worker.shared.config.lock().revision;
    worker.edit_count(0, |_| 10);

    let committed = commit_samples(
        &worker.shared,
        &WorkerConfig {
            groups: vec![group],
            tolerance: 0,
            interval_ms: 100,
        },
        stale_revision,
        vec![vec![Some(Color::new(1, 2, 3))]],
    );

    assert_eq!(committed, Commit::Stale);
    assert_eq!(worker.shared.runtime.lock().counts, vec![10]);
    assert!(worker.drain_events().is_empty());
}

#[test]
fn valid_multi_group_sample_commits_every_increment_atomically() {
    let first = GroupConfig {
        pickers: vec![(0, 0, Color::new(1, 2, 3))],
    };
    let second = GroupConfig {
        pickers: vec![(1, 0, Color::new(4, 5, 6))],
    };
    let worker = test_worker(vec![first.clone(), second.clone()], &[5, 10]);
    let revision = worker.shared.config.lock().revision;
    let cfg = WorkerConfig {
        groups: vec![first, second],
        tolerance: 0,
        interval_ms: 100,
    };

    let samples = vec![
        vec![Some(Color::new(1, 2, 3))],
        vec![Some(Color::new(4, 5, 6))],
    ];
    let committed = commit_samples(&worker.shared, &cfg, revision, samples.clone());

    assert_eq!(committed, Commit::Events);

    let runtime = worker.shared.runtime.lock();
    assert_eq!(runtime.counts, vec![6, 11]);
    assert_eq!(runtime.live_samples, samples);
    assert!(!runtime.counters[0].is_armed());
    assert!(!runtime.counters[1].is_armed());
    assert!(matches!(
        runtime.events.as_slice(),
        [
            SampleEvent::Incremented {
                group_idx: 0,
                new_count: 6
            },
            SampleEvent::Incremented {
                group_idx: 1,
                new_count: 11
            }
        ]
    ));
}

#[test]
fn public_topology_changes_reject_mismatched_counter_lengths() {
    let group = GroupConfig {
        pickers: Vec::new(),
    };
    let invalid = WorkerConfig {
        groups: vec![group.clone(), group.clone()],
        tolerance: 0,
        interval_ms: 100,
    };
    assert!(CaptureWorker::start(
        CaptureSource::default(),
        invalid.clone(),
        &seeds(&[0]),
        Box::new(|| {}),
    )
    .is_err());

    let worker = test_worker(vec![group], &[7]);
    assert!(worker.update_config(invalid.clone()).is_err());
    assert!(worker.remove_group(0, invalid).is_err());
    assert!(worker
        .insert_group(
            2,
            WorkerConfig {
                groups: vec![
                    GroupConfig {
                        pickers: Vec::new(),
                    },
                    GroupConfig {
                        pickers: Vec::new(),
                    },
                ],
                tolerance: 0,
                interval_ms: 100,
            },
            NEW_ZONE,
        )
        .is_err());
    assert!(worker
        .remove_group(
            1,
            WorkerConfig {
                groups: Vec::new(),
                tolerance: 0,
                interval_ms: 100,
            },
        )
        .is_err());
    assert_eq!(worker.shared.runtime.lock().counts, vec![7]);
}

#[test]
fn adding_a_group_preserves_existing_counter_state_and_events() {
    let group = GroupConfig {
        pickers: Vec::new(),
    };
    let worker = test_worker(vec![group.clone()], &[5]);
    {
        let mut runtime = worker.shared.runtime.lock();
        let target = [Color::new(1, 2, 3)];
        let mut count = runtime.counts[0];
        runtime.counters[0].tick(&target, &target, 0, &mut count);
        runtime.counts[0] = count;
        runtime.events.push(SampleEvent::Incremented {
            group_idx: 0,
            new_count: count,
        });
    }

    worker
        .insert_group(
            1,
            WorkerConfig {
                groups: vec![group.clone(), group],
                tolerance: 0,
                interval_ms: 100,
            },
            NEW_ZONE,
        )
        .expect("matching topology should be accepted");

    let runtime = worker.shared.runtime.lock();
    assert_eq!(runtime.counts, vec![6, 0]);
    assert!(!runtime.counters[0].is_armed());
    assert!(runtime.counters[1].is_armed());
    assert!(matches!(
        runtime.events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6
        }]
    ));
}

#[test]
fn removing_a_group_remaps_pending_events() {
    let groups = vec![
        GroupConfig {
            pickers: Vec::new(),
        },
        GroupConfig {
            pickers: Vec::new(),
        },
    ];
    let worker = test_worker(groups, &[3, 8]);
    worker
        .shared
        .runtime
        .lock()
        .events
        .push(SampleEvent::Incremented {
            group_idx: 1,
            new_count: 8,
        });

    worker
        .remove_group(
            0,
            WorkerConfig {
                groups: vec![GroupConfig {
                    pickers: Vec::new(),
                }],
                tolerance: 0,
                interval_ms: 100,
            },
        )
        .expect("matching topology should be accepted");

    let runtime = worker.shared.runtime.lock();
    assert_eq!(runtime.counts, vec![8]);
    assert!(matches!(
        runtime.events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 8
        }]
    ));
}

#[test]
fn dropping_worker_interrupts_a_long_idle_wait() {
    let started = Instant::now();
    let worker = CaptureWorker::start(
        CaptureSource::default(),
        WorkerConfig {
            groups: vec![GroupConfig {
                pickers: Vec::new(),
            }],
            tolerance: 0,
            interval_ms: 10_000,
        },
        &seeds(&[0]),
        Box::new(|| {}),
    )
    .expect("worker thread should start");

    drop(worker);

    assert!(started.elapsed() < Duration::from_millis(500));
}

#[test]
fn shutdown_returns_events_committed_before_the_worker_stops() {
    let worker = test_worker(
        vec![GroupConfig {
            pickers: Vec::new(),
        }],
        &[6],
    );
    worker
        .shared
        .runtime
        .lock()
        .events
        .push(SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6,
        });

    let (events, armed) = worker.shutdown();

    assert!(matches!(
        events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6
        }]
    ));
    assert_eq!(armed, vec![true]);
}
