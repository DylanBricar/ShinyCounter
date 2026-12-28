use crate::i18n::Lang;
use crate::types::Config;
use anyhow::{Context, Result};
use std::fs::{File, TryLockError};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a second launch waits for the first one to exit. Covers the update
/// flow, where the new executable starts while the old one is still closing.
const INSTANCE_WAIT: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadWarning {
    /// The config was unreadable as JSON; the copy of the last good launch is used.
    RestoredPrevious { damaged_copy: PathBuf },
    /// The config is gone; the copy of the last good launch is used.
    RestoredMissing,
    /// The config was unreadable as JSON and no earlier copy was usable.
    StartedEmpty { damaged_copy: PathBuf },
    /// The existing file could not be read or set aside. Saving is off so it is
    /// never overwritten.
    SavingDisabled { reason: String },
}

#[derive(Debug)]
pub struct LoadOutcome {
    pub config: Config,
    pub warning: Option<LoadWarning>,
    /// Where to save. `None` when saving could destroy data we failed to read.
    pub save_path: Option<PathBuf>,
}

impl LoadOutcome {
    fn saving_disabled(reason: String) -> Self {
        Self {
            config: Config::default(),
            warning: Some(LoadWarning::SavingDisabled { reason }),
            save_path: None,
        }
    }
}

fn config_dir() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .context("could not resolve OS config directory")?
        .join("ShinyCounter");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {dir:?}"))?;
    Ok(dir)
}

/// Load the config, never losing a file that exists but cannot be used.
pub fn load() -> LoadOutcome {
    match config_dir() {
        Ok(dir) => load_from_path(dir.join("config.json")),
        Err(e) => LoadOutcome::saving_disabled(format!("{e:#}")),
    }
}

/// Read only: another instance owns the files.
pub fn saved_language() -> Lang {
    config_dir()
        .ok()
        .and_then(|dir| std::fs::read(dir.join("config.json")).ok())
        .and_then(|raw| parse_config(&raw).ok())
        .map_or_else(Lang::default, |config| config.language)
}

fn load_from_path(path: PathBuf) -> LoadOutcome {
    let raw = match std::fs::read(&path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => return load_without_config(path),
        Err(e) => return LoadOutcome::saving_disabled(format!("{}: {e}", path.display())),
    };
    if let Ok(config) = parse_config(&raw) {
        // Best effort: without this copy the app still works, and the next
        // launch tries again.
        let _ = write_durably(&previous_path(&path), &raw);
        return LoadOutcome {
            config,
            warning: None,
            save_path: Some(path),
        };
    }
    let damaged_copy = match set_aside(&path, &raw) {
        Ok(copy) => copy,
        Err(e) => return LoadOutcome::saving_disabled(format!("{e:#}")),
    };
    let previous = std::fs::read(previous_path(&path))
        .ok()
        .and_then(|raw| parse_config(&raw).ok());
    let (config, warning) = match previous {
        Some(config) => (config, LoadWarning::RestoredPrevious { damaged_copy }),
        None => (
            Config::default(),
            LoadWarning::StartedEmpty { damaged_copy },
        ),
    };
    LoadOutcome {
        config,
        warning: Some(warning),
        save_path: Some(path),
    }
}

/// A first launch has neither file. With only the earlier copy left, the config
/// was lost, and the next launch would replace that copy.
fn load_without_config(path: PathBuf) -> LoadOutcome {
    let previous = previous_path(&path);
    let raw = match std::fs::read(&previous) {
        Ok(raw) => raw,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return LoadOutcome {
                config: Config::default(),
                warning: None,
                save_path: Some(path),
            }
        }
        Err(e) => return LoadOutcome::saving_disabled(format!("{}: {e}", previous.display())),
    };
    let (config, warning) = match parse_config(&raw) {
        Ok(config) => (config, LoadWarning::RestoredMissing),
        Err(_) => match set_aside(&previous, &raw) {
            Ok(damaged_copy) => (
                Config::default(),
                LoadWarning::StartedEmpty { damaged_copy },
            ),
            Err(e) => return LoadOutcome::saving_disabled(format!("{e:#}")),
        },
    };
    LoadOutcome {
        config,
        warning: Some(warning),
        save_path: Some(path),
    }
}

fn parse_config(raw: &[u8]) -> serde_json::Result<Config> {
    let mut config: Config = serde_json::from_slice(raw)?;
    config.ensure_invariants();
    Ok(config)
}

fn previous_path(path: &Path) -> PathBuf {
    path.with_extension("previous.json")
}

fn set_aside(path: &Path, raw: &[u8]) -> Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let copy = path.with_extension(format!("json.invalid-{stamp}.bak"));
    write_durably(&copy, raw)?;
    Ok(copy)
}

pub fn save(config: &Config, path: &Path) -> Result<()> {
    write_durably(path, &serde_json::to_vec_pretty(config)?)
}

/// Write to a sibling temporary file, flush it to disk, then swap it in. The
/// previous content survives a crash, a power cut or a full disk.
fn write_durably(path: &Path, bytes: &[u8]) -> Result<()> {
    let tmp = path.with_extension("tmp");
    let result = (|| {
        let mut file = File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        file.write_all(bytes)
            .with_context(|| format!("writing {}", tmp.display()))?;
        file.sync_all()
            .with_context(|| format!("syncing {}", tmp.display()))?;
        drop(file);
        replace_file(&tmp, path).with_context(|| format!("replacing {}", path.display()))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Rename `tmp` over `path`. On Windows this fails while another program (OBS,
/// an antivirus) holds the destination open, usually for microseconds, so
/// sharing errors are retried for at most about 75 ms.
pub fn replace_file(tmp: &Path, path: &Path) -> std::io::Result<()> {
    const BACKOFF_MS: [u64; 4] = [5, 10, 20, 40];
    for delay_ms in BACKOFF_MS {
        match std::fs::rename(tmp, path) {
            Err(e) if is_sharing_error(&e) => {
                std::thread::sleep(Duration::from_millis(delay_ms));
            }
            result => return result,
        }
    }
    std::fs::rename(tmp, path)
}

fn is_sharing_error(e: &std::io::Error) -> bool {
    // ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION.
    cfg!(windows) && matches!(e.raw_os_error(), Some(5 | 32 | 33))
}

pub enum InstanceLock {
    /// Keep the file open for the life of the process.
    Acquired(File),
    AlreadyRunning,
    /// The file system does not support locks; the app runs without the guard.
    Unavailable,
}

/// Two instances would overwrite each other's counter, so only one may run.
pub fn lock_instance() -> InstanceLock {
    match config_dir() {
        Ok(dir) => lock_in(&dir, INSTANCE_WAIT),
        Err(_) => InstanceLock::Unavailable,
    }
}

fn lock_in(dir: &Path, wait: Duration) -> InstanceLock {
    let Ok(file) = File::create(dir.join("instance.lock")) else {
        return InstanceLock::Unavailable;
    };
    let deadline = std::time::Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return InstanceLock::Acquired(file),
            Err(TryLockError::Error(_)) => return InstanceLock::Unavailable,
            Err(TryLockError::WouldBlock) if std::time::Instant::now() >= deadline => {
                return InstanceLock::AlreadyRunning
            }
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(100)),
        }
    }
}

#[cfg(test)]
mod tests;
