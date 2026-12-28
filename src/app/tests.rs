//! Behaviour of the whole window state, without a screen, a network or the
//! user's own config.

use super::state::{PendingConfirm, ShinyApp};
use eframe::egui;
use shiny_counter::capture_worker::SampleEvent;
use shiny_counter::i18n::Lang;
use shiny_counter::storage::{LoadOutcome, LoadWarning};
use shiny_counter::types::{Color, Config, PickerPoint, Preset};
use std::path::PathBuf;
use std::time::Instant;

fn app_with(config: Config, save_path: Option<PathBuf>) -> ShinyApp {
    ShinyApp::with_config(LoadOutcome {
        config,
        warning: None,
        save_path,
    })
}

fn app() -> ShinyApp {
    app_with(Config::default(), None)
}

fn placed() -> PickerPoint {
    PickerPoint {
        x: 4,
        y: 2,
        target: Color::new(9, 9, 9),
    }
}

fn encounter(new_count: u32) -> SampleEvent {
    SampleEvent::Incremented {
        group_idx: 0,
        new_count,
    }
}

fn scratch_file(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!("shiny-counter-app-{label}-{}", std::process::id()))
}

#[test]
fn watching_needs_a_placed_picker() {
    let mut app = app();
    app.start_watching();
    assert!(!app.running);
    assert_eq!(app.status, app.s().place_pickers_first);

    app.active_mut().groups[0].pickers[0] = placed();
    app.start_watching();
    assert!(app.running);
    assert!(app.active().groups[0].sessions[0].is_open());
}

#[test]
fn encounters_around_a_capture_error_are_all_recorded() {
    let mut app = app();

    let (changed, error) = app.apply_sample_events(vec![
        encounter(1),
        SampleEvent::CaptureError("lost source".into()),
        encounter(2),
    ]);

    assert!(changed);
    assert_eq!(error.as_deref(), Some("lost source"));
    assert_eq!(app.active().total_count(), 2);
    assert_eq!(app.active().groups[0].sessions[0].hits.len(), 2);
}

#[test]
fn a_temporary_capture_problem_keeps_watching() {
    let mut app = app();
    app.active_mut().groups[0].pickers[0] = placed();
    app.start_watching();

    let (_, error) = app.apply_sample_events(vec![SampleEvent::CaptureInterrupted("gone".into())]);

    assert_eq!(error, None);
    assert!(app.running);
    assert!(app.status.contains("gone"));
}

#[test]
fn switching_preset_refreshes_every_field_tied_to_it() {
    let mut config = Config::default();
    config.presets.push(Preset::new("Wailord"));
    config.presets[1].output_file = Some(PathBuf::from("wailord.txt"));
    let mut app = app_with(config, None);
    app.expanded_sessions.insert(0);

    app.switch_preset(1);

    assert_eq!(app.rename_buf, "Wailord");
    assert_eq!(app.output_buf, "wailord.txt");
    assert!(app.expanded_sessions.is_empty());

    app.rename_buf = "  Ho-Oh ".into();
    app.rename_active_preset();
    assert_eq!(app.config.presets[0].name, "Default");
    assert_eq!(app.config.presets[1].name, "Ho-Oh");

    app.rename_buf = " ".into();
    app.rename_active_preset();
    assert_eq!(app.config.presets[1].name, "Ho-Oh");
    assert_eq!(app.rename_buf, "Ho-Oh");
}

#[test]
fn a_new_zone_never_reuses_a_name_in_use() {
    let mut app = app();
    app.add_zone();
    app.add_zone();
    app.pending_confirm = PendingConfirm::DeleteGroup(1);
    app.apply_confirmed();
    app.add_zone();

    let names: Vec<&str> = app
        .active()
        .groups
        .iter()
        .map(|g| g.name.as_str())
        .collect();
    assert_eq!(names, ["Zone 1", "Zone 3", "Zone 2"]);
}

#[test]
fn restoring_a_journal_count_gives_back_the_total_and_stays_reversible() {
    let mut app = app();
    app.add_zone();
    app.active_mut().groups[0].count = 100;
    app.active_mut().groups[1].count = 20;
    app.add_log("before".into());
    app.set_active_count(50);

    app.restore_count(0);

    assert_eq!(app.active().total_count(), 120);
    assert_eq!(app.active().groups[0].count, 100);
    assert_eq!(app.config.log[0].count_at_event, 150);
}

#[test]
fn an_encounter_just_before_a_manual_change_stays_in_the_history() {
    let mut app = app();
    app.active_mut().groups[0].count = 5;

    app.apply_manual_count(vec![encounter(6)], Some(7));

    let zone = &app.active().groups[0];
    assert_eq!(zone.count, 7);
    assert_eq!(zone.sessions[0].hits.len(), 1);
    assert_eq!(app.active().total_count(), 7);
}

#[test]
fn resetting_clears_every_zone_and_rearms_it() {
    let mut app = app();
    app.add_zone();
    for group in &mut app.active_mut().groups {
        group.count = 5;
        group.armed = false;
    }
    app.pending_confirm = PendingConfirm::ResetCounter;
    app.apply_confirmed();

    assert_eq!(app.active().total_count(), 0);
    assert!(app.active().groups.iter().all(|g| g.armed));
}

#[test]
fn rearming_works_while_stopped() {
    let mut app = app();
    app.active_mut().groups[0].armed = false;
    app.rearm_active_counter();
    assert!(app.active().groups[0].armed);
}

#[test]
fn a_failed_save_stays_pending_and_visible_then_recovers() {
    let path = scratch_file("save");
    // A directory in the way of the temporary file makes the save fail.
    let blocker = path.with_extension("tmp");
    std::fs::create_dir_all(&blocker).unwrap();
    let mut app = app_with(Config::default(), Some(path.clone()));
    app.set_active_count(7);

    app.flush_save();
    assert!(app.dirty);
    assert!(app.storage_notice().is_some());

    std::fs::remove_dir(&blocker).unwrap();
    app.flush_save();
    assert!(app.dirty, "retried without waiting");

    app.next_save_at = Instant::now();
    app.flush_save();
    assert!(!app.dirty);
    assert_eq!(app.storage_notice(), None);
    let saved: Config = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(saved.presets[0].groups[0].count, 7);
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn a_damaged_config_is_replaced_without_waiting_for_a_change() {
    let app = ShinyApp::with_config(LoadOutcome {
        config: Config::default(),
        warning: Some(LoadWarning::StartedEmpty {
            damaged_copy: PathBuf::from("copy"),
        }),
        save_path: None,
    });
    assert!(app.dirty);
}

#[test]
fn an_unreadable_config_is_announced_until_the_app_closes() {
    let mut app = ShinyApp::with_config(LoadOutcome {
        config: Config::default(),
        warning: Some(LoadWarning::SavingDisabled {
            reason: "denied".into(),
        }),
        save_path: None,
    });
    app.set_active_count(1);
    app.flush_save();
    assert!(app.storage_notice().unwrap().contains("denied"));
}

#[test]
fn the_output_file_is_written_once_a_path_is_chosen() {
    let path = scratch_file("output");
    let mut app = app();
    app.active_mut().output_file_enabled = true;
    app.set_active_count(12);

    app.set_output_file(Some(path.clone()));

    assert_eq!(std::fs::read_to_string(&path).unwrap(), "12\n");
    std::fs::remove_file(&path).unwrap();
}

#[test]
fn a_busy_port_is_reported_then_retried_while_the_overlay_is_on() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut app = app();
    app.config.server_enabled = true;
    app.config.server_port = taken.local_addr().unwrap().port();

    app.ensure_server();
    assert!(app.server.is_none());
    assert!(app.server_error.is_some());
    assert!(app.config.server_enabled);

    assert!(app.server_notice().unwrap().contains(app.s().server_retry));

    drop(taken);
    app.ensure_server();
    assert!(app.server.is_none(), "retried without waiting");

    app.next_server_try_at = Instant::now();
    app.ensure_server();
    assert!(app.server.is_some());
    assert_eq!(app.server_notice(), None);
}

#[test]
fn a_busy_port_is_not_retried_once_the_overlay_is_off() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut app = app();
    app.config.server_enabled = true;
    app.config.server_port = taken.local_addr().unwrap().port();
    app.ensure_server();
    drop(taken);

    app.config.server_enabled = false;
    app.next_server_try_at = Instant::now();
    app.ensure_server();

    assert!(app.server.is_none());
    assert_eq!(app.server_notice(), None);
}

struct AccessNode {
    node: egui::accesskit::Node,
    focused: bool,
}

/// What a screen reader is given for a window of this height.
fn accessible_nodes(app: &mut ShinyApp, height: f32) -> Vec<AccessNode> {
    let ctx = egui::Context::default();
    ctx.enable_accesskit();
    let mut frame = || {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1180.0, height),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let ctx = ui.ctx().clone();
            app.render_idle(&ctx, ui);
            app.render_confirm_modal(&ctx);
        });
        output.textures_delta.clear();
        output
    };
    // A dialog is only measured on its first frame.
    frame();
    let update = frame().platform_output.accesskit_update.take();
    let update = update.expect("accessibility is on");
    let focus = update.focus;
    let node = |(id, node)| AccessNode {
        node,
        focused: id == focus,
    };
    update.nodes.into_iter().map(node).collect()
}

#[test]
fn the_status_line_stays_inside_the_smallest_window() {
    let mut app = app();
    app.status = "status under test".into();
    let nodes = accessible_nodes(&mut app, 580.0);
    let status = nodes
        .iter()
        .map(|n| &n.node)
        .find(|n| [n.label(), n.value()].contains(&Some("status under test")))
        .expect("status is rendered");
    assert!(status.bounds().unwrap().y1 <= 580.0);
    assert_eq!(status.live(), Some(egui::accesskit::Live::Polite));
}

#[test]
fn a_confirmation_opens_with_the_safe_choice_focused() {
    let mut app = app();
    app.pending_confirm = PendingConfirm::DeletePreset;
    let nodes = accessible_nodes(&mut app, 820.0);
    let cancel = Some(app.s().cancel);
    let is_focused = |n: &&AccessNode| n.focused && n.node.label() == cancel;
    assert_eq!(nodes.iter().filter(is_focused).count(), 1);
}

#[test]
fn every_button_has_a_name_a_screen_reader_can_say() {
    for lang in [Lang::Fr, Lang::En] {
        let mut app = app();
        app.config.language = lang;
        app.show_settings = true;
        app.show_history = true;
        app.add_zone();
        app.add_log("note".into());
        app.open_session();
        app.pending_confirm = PendingConfirm::ClearLog;

        let buttons: Vec<Option<String>> = accessible_nodes(&mut app, 4000.0)
            .iter()
            .map(|n| &n.node)
            .filter(|node| node.role() == egui::accesskit::Role::Button)
            .map(|node| node.label().map(str::to_string))
            .collect();

        assert!(buttons.len() > 20, "{buttons:?}");
        for name in &buttons {
            let name = name.as_deref().unwrap_or_default();
            assert!(name.chars().count() > 1, "unnamed button in {buttons:?}");
        }
        for expected in [app.s().delete_entry, app.s().restore_count, app.s().cancel] {
            assert!(
                buttons.iter().flatten().any(|name| name == expected),
                "{expected} missing from {buttons:?}"
            );
        }
    }
}
