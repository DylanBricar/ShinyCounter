use super::{CounterSeed, SampleEvent};
use crate::counter::CounterState;
use crate::types::Color;

pub(super) struct RuntimeState {
    pub(super) events: Vec<SampleEvent>,
    pub(super) live_samples: Vec<Vec<Option<Color>>>,
    pub(super) counters: Vec<CounterState>,
    pub(super) counts: Vec<u32>,
}

impl RuntimeState {
    pub(super) fn new(seeds: &[CounterSeed]) -> Self {
        Self {
            events: Vec::new(),
            live_samples: vec![Vec::new(); seeds.len()],
            counters: seeds.iter().map(|s| CounterState::new(s.armed)).collect(),
            counts: seeds.iter().map(|s| s.count).collect(),
        }
    }

    pub(super) fn set_count(&mut self, group_idx: usize, value: u32) {
        if let Some(slot) = self.counts.get_mut(group_idx) {
            *slot = value;
        }
        self.events.retain(|event| match event {
            SampleEvent::Incremented { group_idx: gi, .. }
            | SampleEvent::Armed { group_idx: gi } => *gi != group_idx,
            SampleEvent::CaptureInterrupted(_)
            | SampleEvent::CaptureResumed
            | SampleEvent::CaptureError(_) => true,
        });
    }

    pub(super) fn insert_group(&mut self, group_idx: usize, seed: CounterSeed) {
        self.live_samples.insert(group_idx, Vec::new());
        self.counters
            .insert(group_idx, CounterState::new(seed.armed));
        self.counts.insert(group_idx, seed.count);
        for event in &mut self.events {
            match event {
                SampleEvent::Incremented { group_idx: gi, .. }
                | SampleEvent::Armed { group_idx: gi }
                    if *gi >= group_idx =>
                {
                    *gi += 1;
                }
                SampleEvent::Incremented { .. }
                | SampleEvent::Armed { .. }
                | SampleEvent::CaptureInterrupted(_)
                | SampleEvent::CaptureResumed
                | SampleEvent::CaptureError(_) => {}
            }
        }
    }

    pub(super) fn remove_group(&mut self, group_idx: usize) {
        self.live_samples.remove(group_idx);
        self.counters.remove(group_idx);
        self.counts.remove(group_idx);
        self.events.retain_mut(|event| match event {
            SampleEvent::Incremented { group_idx: gi, .. }
            | SampleEvent::Armed { group_idx: gi } => {
                if *gi == group_idx {
                    return false;
                }
                if *gi > group_idx {
                    *gi -= 1;
                }
                true
            }
            SampleEvent::CaptureInterrupted(_)
            | SampleEvent::CaptureResumed
            | SampleEvent::CaptureError(_) => true,
        });
    }
}
