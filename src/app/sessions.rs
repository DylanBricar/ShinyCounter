use super::helpers::{epoch_now, format_local_now};
use super::state::ShinyApp;
use shiny_counter::types::{Config, HitRecord, PickerGroup, Preset, SessionRecord};

pub(super) fn close_open_sessions_from_previous_run(config: &mut Config) -> bool {
    let mut changed = false;
    for preset in &mut config.presets {
        for group in &mut preset.groups {
            for session in &mut group.sessions {
                if session.is_open() {
                    if let Some(hit) = session.hits.last() {
                        session.ended_at_epoch = Some(hit.epoch_secs);
                        session.ended_at = Some(hit.timestamp.clone());
                    } else {
                        session.ended_at_epoch = Some(session.started_at_epoch);
                        if !session.started_at.is_empty() {
                            session.ended_at = Some(session.started_at.clone());
                        }
                    }
                    changed = true;
                }
            }
        }
    }
    changed
}

pub(super) fn open_group_session(group: &mut PickerGroup, now: i64, stamp: &str) {
    if let Some(last) = group.sessions.last_mut() {
        if last.is_open() {
            last.ended_at_epoch = Some(now);
            last.ended_at = Some(stamp.to_owned());
        }
    }
    group.sessions.push(SessionRecord {
        started_at_epoch: now,
        started_at: stamp.to_owned(),
        ended_at_epoch: None,
        ended_at: None,
        hits: Vec::new(),
    });
}

pub(super) fn open_sessions(preset: &mut Preset, now: i64, stamp: &str) {
    for group in &mut preset.groups {
        open_group_session(group, now, stamp);
    }
}

pub(super) fn close_sessions(preset: &mut Preset, now: i64, stamp: &str) {
    for group in &mut preset.groups {
        if let Some(last) = group.sessions.last_mut() {
            if last.is_open() {
                last.ended_at_epoch = Some(now);
                last.ended_at = Some(stamp.to_owned());
            }
        }
    }
}

impl ShinyApp {
    /// Record a hit in a specific group's session history.
    pub(super) fn record_hit_group(&mut self, group_idx: usize, count: u32) {
        let now = epoch_now();
        let lang = self.config.language;
        let preset_idx = self.active_idx();
        let Some(group) = self.config.presets[preset_idx].groups.get_mut(group_idx) else {
            return;
        };
        let need_open = group.sessions.last().map(|s| !s.is_open()).unwrap_or(true);
        if need_open {
            group.sessions.push(SessionRecord {
                started_at_epoch: now,
                started_at: format_local_now(lang),
                ended_at_epoch: None,
                ended_at: None,
                hits: Vec::new(),
            });
        }
        let Some(session) = group.sessions.last_mut() else {
            return;
        };
        let prev = session
            .hits
            .last()
            .map(|h| h.epoch_secs)
            .unwrap_or(session.started_at_epoch);
        let delta = (now - prev).max(0);
        session.hits.push(HitRecord {
            timestamp: format_local_now(lang),
            epoch_secs: now,
            delta_secs: delta,
            index: count,
        });
    }

    pub(super) fn open_session(&mut self) {
        let now = epoch_now();
        let stamp = format_local_now(self.config.language);
        open_sessions(self.active_mut(), now, &stamp);
    }

    pub(super) fn close_session(&mut self) {
        let now = epoch_now();
        let stamp = format_local_now(self.config.language);
        close_sessions(self.active_mut(), now, &stamp);
    }

    /// Close the open session in every group of the active preset.
    /// Used when the capture source fails — all groups stop together.
    pub(super) fn close_all_sessions(&mut self) {
        let now = epoch_now();
        let stamp = format_local_now(self.config.language);
        close_sessions(self.active_mut(), now, &stamp);
    }
}
