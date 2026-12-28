use super::sampling::commit_samples;
use super::*;
use std::time::{Duration, Instant};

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
            runtime: Mutex::new(RuntimeState::new(counts)),
            alive: AtomicBool::new(true),
        }),
        source: CaptureSource::default(),
        handle: None,
    }
}

#[test]
fn manual_count_change_discards_a_stale_increment_event() {
    let mut runtime = RuntimeState::new(&[5]);
    runtime.events.push(SampleEvent::Incremented {
        group_idx: 0,
        new_count: 6,
    });

    runtime.set_count(0, 10);

    assert_eq!(runtime.counts, vec![10]);
    assert!(runtime.events.is_empty());
}

#[test]
fn replacing_preset_resets_all_runtime_state_together() {
    let mut runtime = RuntimeState::new(&[5, 9]);
    runtime.counters[0].tick(&[Color::new(1, 2, 3)], &[Color::new(1, 2, 3)], 0, &mut 5);
    runtime.events.push(SampleEvent::Armed { group_idx: 1 });

    runtime.replace_counts(&[42]);

    assert_eq!(runtime.counts, vec![42]);
    assert_eq!(runtime.counters.len(), 1);
    assert!(runtime.counters[0].is_armed());
    assert_eq!(runtime.live_samples, vec![Vec::<Color>::new()]);
    assert!(runtime.events.is_empty());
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
    worker.set_count(0, 10);

    let committed = commit_samples(
        &worker.shared,
        &WorkerConfig {
            groups: vec![group],
            tolerance: 0,
            interval_ms: 100,
        },
        stale_revision,
        vec![Some((vec![Color::new(1, 2, 3)], vec![Color::new(1, 2, 3)]))],
    );

    assert!(!committed);
    assert_eq!(worker.count(0), 10);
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

    assert!(commit_samples(
        &worker.shared,
        &cfg,
        revision,
        vec![
            Some((vec![Color::new(1, 2, 3)], vec![Color::new(1, 2, 3)])),
            Some((vec![Color::new(4, 5, 6)], vec![Color::new(4, 5, 6)])),
        ],
    ));

    let runtime = worker.shared.runtime.lock();
    assert_eq!(runtime.counts, vec![6, 11]);
    assert_eq!(runtime.live_samples[0], vec![Color::new(1, 2, 3)]);
    assert_eq!(runtime.live_samples[1], vec![Color::new(4, 5, 6)]);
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
    assert!(CaptureWorker::start(CaptureSource::default(), invalid.clone(), &[0]).is_err());

    let worker = test_worker(vec![group], &[7]);
    assert!(worker.replace_config(invalid.clone(), &[7]).is_err());
    assert!(worker.update_config(invalid.clone()).is_err());
    assert!(worker.insert_group(1, invalid.clone(), &[7]).is_err());
    assert!(worker.remove_group(0, invalid, &[7]).is_err());
    assert!(worker.set_counts(&[7, 8]).is_err());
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
            &[7, 8],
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
            &[],
        )
        .is_err());
    assert_eq!(worker.count(0), 7);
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
            &[6, 0],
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
            &[8],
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
        &[0],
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

    let events = worker.shutdown();

    assert!(matches!(
        events.as_slice(),
        [SampleEvent::Incremented {
            group_idx: 0,
            new_count: 6
        }]
    ));
}
