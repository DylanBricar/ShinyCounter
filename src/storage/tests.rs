use super::*;
use crate::types::Preset;

/// A directory removed when the test ends, even on failure.
struct TestDir(PathBuf);

impl TestDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "shiny-counter-storage-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn config(&self) -> PathBuf {
        self.0.join("config.json")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn config_named(name: &str) -> Config {
    let mut config = Config::default();
    config.presets[0].name = name.into();
    config.presets[0].groups[0].count = 4_096;
    config
}

#[test]
fn round_trip_json() {
    let mut cfg = Config::default();
    cfg.presets.push(Preset::new("Wailord Switch"));
    cfg.active_preset_index = 1;
    let raw = serde_json::to_string(&cfg).unwrap();
    let back: Config = serde_json::from_str(&raw).unwrap();
    assert_eq!(back.presets.len(), 2);
    assert_eq!(back.active_preset_index, 1);
    assert_eq!(back.presets[1].name, "Wailord Switch");
}

#[test]
fn a_first_launch_starts_empty_without_a_notice() {
    let dir = TestDir::new("first");

    let loaded = load_from_path(dir.config());

    assert_eq!(loaded.config.presets[0].name, "Default");
    assert_eq!(loaded.warning, None);
    assert_eq!(loaded.save_path, Some(dir.config()));
}

#[test]
fn a_missing_config_is_restored_from_the_last_good_launch() {
    let dir = TestDir::new("missing");
    save(&config_named("Old"), &previous_path(&dir.config())).unwrap();

    let loaded = load_from_path(dir.config());

    assert_eq!(loaded.config.presets[0].name, "Old");
    assert_eq!(loaded.config.presets[0].groups[0].count, 4_096);
    assert_eq!(loaded.warning, Some(LoadWarning::RestoredMissing));
    assert_eq!(loaded.save_path, Some(dir.config()));
}

#[test]
fn a_damaged_copy_left_alone_is_kept_aside() {
    let dir = TestDir::new("missing-damaged");
    std::fs::write(previous_path(&dir.config()), b"{ broken").unwrap();

    let loaded = load_from_path(dir.config());

    let Some(LoadWarning::StartedEmpty { damaged_copy }) = loaded.warning else {
        panic!("the damaged copy must be announced");
    };
    assert_eq!(std::fs::read(damaged_copy).unwrap(), b"{ broken");
}

#[test]
fn a_damaged_config_restores_the_last_good_launch() {
    let dir = TestDir::new("restore");
    save(&config_named("Wailord"), &dir.config()).unwrap();
    assert_eq!(load_from_path(dir.config()).warning, None);

    // A power cut can leave an empty or non-UTF-8 file.
    for damaged in [b"".as_slice(), b"\xff\xfe{ not json"] {
        std::fs::write(dir.config(), damaged).unwrap();
        let loaded = load_from_path(dir.config());

        assert_eq!(loaded.config.presets[0].name, "Wailord");
        assert_eq!(loaded.config.presets[0].groups[0].count, 4_096);
        let Some(LoadWarning::RestoredPrevious { damaged_copy }) = loaded.warning else {
            panic!("expected a restore, got {:?}", loaded.warning);
        };
        assert_eq!(std::fs::read(damaged_copy).unwrap(), damaged);
    }
}

#[test]
fn a_damaged_config_without_an_older_copy_is_set_aside() {
    let dir = TestDir::new("damaged");
    std::fs::write(dir.config(), "{ not valid json").unwrap();

    let loaded = load_from_path(dir.config());

    assert_eq!(loaded.config.presets.len(), 1);
    assert_eq!(loaded.save_path, Some(dir.config()));
    let Some(LoadWarning::StartedEmpty { damaged_copy }) = loaded.warning else {
        panic!("expected an empty start, got {:?}", loaded.warning);
    };
    assert_eq!(
        std::fs::read_to_string(damaged_copy).unwrap(),
        "{ not valid json"
    );
}

#[test]
fn an_unreadable_config_is_never_overwritten() {
    let dir = TestDir::new("unreadable");
    // Reading a directory fails with something other than "not found".
    std::fs::create_dir(dir.config()).unwrap();

    let loaded = load_from_path(dir.config());

    assert_eq!(loaded.save_path, None);
    assert!(matches!(
        loaded.warning,
        Some(LoadWarning::SavingDisabled { .. })
    ));
}

#[test]
fn saving_replaces_an_existing_config_and_leaves_no_temporary_file() {
    let dir = TestDir::new("replace");
    std::fs::write(dir.config(), "old config").unwrap();

    save(&config_named("Updated"), &dir.config()).expect("existing config should be replaced");

    let loaded = load_from_path(dir.config());
    assert_eq!(loaded.config.presets[0].name, "Updated");
    assert!(!dir.config().with_extension("tmp").exists());
}

#[test]
fn a_failed_save_keeps_the_existing_config() {
    let dir = TestDir::new("failed");
    save(&config_named("Kept"), &dir.config()).unwrap();
    // A directory where the temporary file goes makes the write fail.
    std::fs::create_dir(dir.config().with_extension("tmp")).unwrap();

    assert!(save(&config_named("Lost"), &dir.config()).is_err());
    assert_eq!(load_from_path(dir.config()).config.presets[0].name, "Kept");
}

#[test]
fn only_one_instance_can_hold_the_lock() {
    let dir = TestDir::new("lock");
    let first = lock_in(&dir.0, Duration::ZERO);
    assert!(matches!(first, InstanceLock::Acquired(_)));
    assert!(matches!(
        lock_in(&dir.0, Duration::ZERO),
        InstanceLock::AlreadyRunning
    ));

    drop(first);

    assert!(matches!(
        lock_in(&dir.0, Duration::ZERO),
        InstanceLock::Acquired(_)
    ));
}
