use super::SampleEvent;
use crate::counter::CounterState;
use crate::types::Color;

pub(super) struct RuntimeState {
    pub(super) events: Vec<SampleEvent>,
    pub(super) live_samples: Vec<Vec<Color>>,
    pub(super) counters: Vec<CounterState>,
    pub(super) counts: Vec<u32>,
}

impl RuntimeState {
    pub(super) fn new(counts: &[u32]) -> Self {
        Self {
            events: Vec::new(),
            live_samples: vec![Vec::new(); counts.len()],
            counters: vec![CounterState::default(); counts.len()],
            counts: counts.to_vec(),
        }
    }

    pub(super) fn replace_counts(&mut self, counts: &[u32]) {
        *self = Self::new(counts);
    }

    pub(super) fn set_count(&mut self, group_idx: usize, value: u32) {
        if let Some(slot) = self.counts.get_mut(group_idx) {
            *slot = value;
        }
        self.events.retain(|event| match event {
            SampleEvent::Incremented { group_idx: gi, .. }
            | SampleEvent::Armed { group_idx: gi } => *gi != group_idx,
            SampleEvent::CaptureError(_) => true,
        });
    }

    pub(super) fn insert_group(&mut self, group_idx: usize, count: u32) -> bool {
        if group_idx > self.counts.len() {
            return false;
        }
        self.live_samples.insert(group_idx, Vec::new());
        self.counters.insert(group_idx, CounterState::default());
        self.counts.insert(group_idx, count);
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
                | SampleEvent::CaptureError(_) => {}
            }
        }
        true
    }

    pub(super) fn remove_group(&mut self, group_idx: usize) -> bool {
        if group_idx >= self.counts.len() {
            return false;
        }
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
            SampleEvent::CaptureError(_) => true,
        });
        true
    }
}
