use super::super::sampling::Outage;
use super::*;

/// One zone watching one picker for `TARGET`, fed one colour per frame.
struct Hunt {
    worker: CaptureWorker,
    cfg: WorkerConfig,
}

const TARGET: Color = Color { r: 1, g: 2, b: 3 };
const OTHER: Color = Color {
    r: 90,
    g: 90,
    b: 90,
};

impl Hunt {
    fn start(count: u32, armed: bool) -> Self {
        let groups = vec![GroupConfig {
            pickers: vec![(0, 0, TARGET)],
        }];
        let worker = test_worker(groups.clone(), &[]);
        *worker.shared.runtime.lock() = RuntimeState::new(&[CounterSeed { count, armed }]);
        let cfg = WorkerConfig {
            groups,
            tolerance: 0,
            interval_ms: 100,
        };
        Self { worker, cfg }
    }

    fn see(&self, color: Option<Color>) -> Commit {
        let revision = self.worker.shared.config.lock().revision;
        commit_samples(&self.worker.shared, &self.cfg, revision, vec![vec![color]])
    }

    fn stop(self) -> (u32, bool) {
        let count = self.worker.shared.runtime.lock().counts[0];
        (count, self.worker.shutdown().1[0])
    }
}

#[test]
fn stopping_and_starting_on_the_same_frame_counts_it_once() {
    let hunt = Hunt::start(0, true);
    assert_eq!(hunt.see(Some(TARGET)), Commit::Events);
    let (count, armed) = hunt.stop();
    assert_eq!((count, armed), (1, false));

    let resumed = Hunt::start(count, armed);
    assert_eq!(resumed.see(Some(TARGET)), Commit::Quiet);
    assert_eq!(resumed.see(Some(OTHER)), Commit::Events);
    assert_eq!(resumed.see(Some(TARGET)), Commit::Events);
    assert_eq!(resumed.stop(), (2, false));
}

#[test]
fn a_picker_outside_the_source_neither_counts_nor_rearms() {
    let hunt = Hunt::start(4, false);

    assert_eq!(hunt.see(None), Commit::Quiet);
    assert_eq!(hunt.worker.live_samples(0), vec![None]);
    assert_eq!(hunt.see(Some(TARGET)), Commit::Quiet);

    assert_eq!(hunt.stop(), (4, false));
}

#[test]
fn a_capture_outage_is_reported_once_then_ends_after_the_retry_window() {
    let start = Instant::now();
    let after = |seconds| start + Duration::from_secs(seconds);
    let mut outage = Outage::default();

    assert!(outage.on_success().is_none());
    assert!(matches!(
        outage.on_failure(start, "lost".into()),
        Some(SampleEvent::CaptureInterrupted(_))
    ));
    assert!(outage.on_failure(after(29), "lost".into()).is_none());
    assert!(matches!(
        outage.on_success(),
        Some(SampleEvent::CaptureResumed)
    ));

    // The window starts again after a recovery.
    assert!(outage.on_failure(after(40), "lost".into()).is_some());
    assert!(outage.on_failure(after(69), "lost".into()).is_none());
    assert!(matches!(
        outage.on_failure(after(70), "lost".into()),
        Some(SampleEvent::CaptureError(_))
    ));
}
