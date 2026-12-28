use super::*;
use crate::app::sampling::partition_capture_errors;
use crate::app::sessions::{close_sessions, open_group_session, open_sessions};
use shiny_counter::capture_worker::SampleEvent;
use shiny_counter::types::{HitRecord, PickerGroup, SessionRecord};

#[test]
fn previous_empty_open_sessions_are_closed_to_their_start_time() {
    let mut config = Config::default();
    config.presets[0].groups[0].sessions.push(SessionRecord {
        started_at_epoch: 123,
        started_at: "start".into(),
        ended_at_epoch: None,
        ended_at: None,
        hits: Vec::new(),
    });

    let changed = close_open_sessions_from_previous_run(&mut config);

    assert!(changed);
    let session = &config.presets[0].groups[0].sessions[0];
    assert_eq!(session.ended_at_epoch, Some(123));
    assert!(!session.is_open());
}

#[test]
fn all_previous_open_sessions_are_closed() {
    let mut config = Config::default();
    config.presets[0].groups[0].sessions = vec![
        SessionRecord {
            started_at_epoch: 10,
            started_at: "first".into(),
            ended_at_epoch: None,
            ended_at: None,
            hits: Vec::new(),
        },
        SessionRecord {
            started_at_epoch: 20,
            started_at: "second".into(),
            ended_at_epoch: None,
            ended_at: None,
            hits: vec![HitRecord {
                timestamp: "hit".into(),
                epoch_secs: 25,
                delta_secs: 5,
                index: 1,
            }],
        },
    ];

    let changed = close_open_sessions_from_previous_run(&mut config);

    assert!(changed);
    assert_eq!(
        config.presets[0].groups[0].sessions[0].ended_at_epoch,
        Some(10)
    );
    assert_eq!(
        config.presets[0].groups[0].sessions[1].ended_at_epoch,
        Some(25)
    );
    assert!(config.presets[0].groups[0]
        .sessions
        .iter()
        .all(|s| !s.is_open()));
}

#[test]
fn watching_sessions_open_and_close_for_every_zone() {
    let mut preset = Preset::new("Multi-zone");
    preset
        .groups
        .push(shiny_counter::types::PickerGroup::new("Zone 2"));

    open_sessions(&mut preset, 100, "start");
    assert!(preset
        .groups
        .iter()
        .all(|group| { group.sessions.len() == 1 && group.sessions[0].is_open() }));

    close_sessions(&mut preset, 125, "end");
    assert!(preset.groups.iter().all(|group| {
        group.sessions[0].ended_at_epoch == Some(125)
            && group.sessions[0].ended_at.as_deref() == Some("end")
    }));
}

#[test]
fn a_new_zone_can_start_its_session_while_watching() {
    let mut group = PickerGroup::new("Zone 2");

    open_group_session(&mut group, 200, "created");

    assert_eq!(group.sessions.len(), 1);
    assert_eq!(group.sessions[0].started_at_epoch, 200);
    assert!(group.sessions[0].is_open());
}

#[test]
fn removing_a_zone_recomputes_total_and_active_index() {
    let mut preset = Preset::new("Multi-zone");
    preset.groups[0].count = 3;
    preset.groups.push(PickerGroup::new("Zone 2"));
    preset.groups[1].count = 7;
    preset.groups.push(PickerGroup::new("Zone 3"));
    preset.groups[2].count = 11;
    preset.active_group_index = 2;
    preset.count = 21;

    assert!(remove_picker_group(&mut preset, 1));

    assert_eq!(preset.groups.len(), 2);
    assert_eq!(preset.active_group_index, 1);
    assert_eq!(preset.count, 14);
}

#[test]
fn removing_zones_keeps_the_same_logical_zone_selected() {
    for (active, removed, expected) in [(1, 0, 0), (1, 1, 0), (1, 2, 1)] {
        let mut preset = Preset::new("Multi-zone");
        preset.groups.push(PickerGroup::new("Zone 2"));
        preset.groups.push(PickerGroup::new("Zone 3"));
        preset.active_group_index = active;

        assert!(remove_picker_group(&mut preset, removed));
        assert_eq!(
            preset.active_group_index, expected,
            "active={active}, removed={removed}"
        );
    }
}

#[test]
fn capture_error_partition_keeps_increments_before_and_after_the_error() {
    for events in [
        vec![
            SampleEvent::Incremented {
                group_idx: 0,
                new_count: 1,
            },
            SampleEvent::CaptureError("lost source".into()),
        ],
        vec![
            SampleEvent::CaptureError("lost source".into()),
            SampleEvent::Incremented {
                group_idx: 0,
                new_count: 1,
            },
        ],
    ] {
        let (events, error) = partition_capture_errors(events);

        assert_eq!(error.as_deref(), Some("lost source"));
        assert!(matches!(
            events.as_slice(),
            [SampleEvent::Incremented {
                group_idx: 0,
                new_count: 1
            }]
        ));
    }
}
