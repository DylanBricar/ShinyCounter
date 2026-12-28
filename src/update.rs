//! Background GitHub release checker + downloader. One worker thread on
//! launch (and on user request) hits the public Releases API, then optionally
//! streams the matching binary asset into the OS Downloads folder.

mod download;

use anyhow::{anyhow, bail, Context, Result};
use parking_lot::Mutex;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use download::{
    download_asset, is_trusted_asset_url, is_trusted_release_url, parse_sha256_digest,
    MAX_ASSET_BYTES,
};

const REPO_OWNER: &str = "DylanBricar";
const REPO_NAME: &str = "ShinyCounter";
const USER_AGENT: &str = concat!("ShinyCounter/", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone)]
pub struct UpdateAsset {
    pub url: String,
    pub name: String,
    pub size: u64,
    pub digest: String,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub latest_version: String,
    pub release_url: String,
    pub release_name: String,
    pub published_at: String,
    pub current_version: String,
    pub asset: Option<UpdateAsset>,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate {
        current: String,
    },
    Available(UpdateInfo),
    Downloading {
        info: UpdateInfo,
        percent: u8,
    },
    Downloaded {
        info: UpdateInfo,
        path: PathBuf,
    },
    Error(String),
}

#[derive(Default, Clone)]
pub struct UpdateChannel {
    inner: Arc<Mutex<UpdateStatus>>,
}

impl UpdateChannel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn status(&self) -> UpdateStatus {
        self.inner.lock().clone()
    }

    pub fn set(&self, status: UpdateStatus) {
        *self.inner.lock() = status;
    }
}

/// Spawn a thread that asks GitHub for the latest release once. A second
/// call while a check is already in flight is dropped silently to keep us
/// well under GitHub's anonymous rate limit (60 req/hour/IP).
pub fn spawn_check(channel: UpdateChannel) {
    if matches!(
        channel.status(),
        UpdateStatus::Checking | UpdateStatus::Downloading { .. }
    ) {
        return;
    }
    channel.set(UpdateStatus::Checking);
    let worker_channel = channel.clone();
    if let Err(e) = thread::Builder::new()
        .name("shiny-counter-update".into())
        .spawn(move || match fetch_latest() {
            Ok(release) => worker_channel.set(decide(release)),
            Err(e) => worker_channel.set(UpdateStatus::Error(e.to_string())),
        })
    {
        channel.set(UpdateStatus::Error(format!(
            "could not start update check: {e}"
        )));
    }
}

/// Spawn a thread that streams the platform-matching asset to the user's
/// Downloads folder, reporting percentage progress as it goes.
///
/// A second concurrent call while another download is already in flight is
/// silently ignored - the existing worker keeps going.
pub fn spawn_download(channel: UpdateChannel, info: UpdateInfo) {
    if matches!(
        channel.status(),
        UpdateStatus::Downloading { .. } | UpdateStatus::Downloaded { .. }
    ) {
        return;
    }
    channel.set(UpdateStatus::Downloading {
        info: info.clone(),
        percent: 0,
    });
    let failure_channel = channel.clone();
    if let Err(e) = thread::Builder::new()
        .name("shiny-counter-download".into())
        .spawn({
            let info = info.clone();
            let channel = channel.clone();
            move || match download_asset(&info, |pct| {
                channel.set(UpdateStatus::Downloading {
                    info: info.clone(),
                    percent: pct,
                });
            }) {
                Ok(path) => channel.set(UpdateStatus::Downloaded { info, path }),
                Err(e) => channel.set(UpdateStatus::Error(e.to_string())),
            }
        })
    {
        failure_channel.set(UpdateStatus::Error(format!(
            "could not start download: {e}"
        )));
    }
}

fn decide(latest: ReleaseDto) -> UpdateStatus {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let cur_sv = semver::Version::parse(&current).ok();
    let tag = latest.tag_name.trim_start_matches('v').to_string();
    let new_sv = semver::Version::parse(&tag).ok();
    match (cur_sv, new_sv) {
        (Some(c), Some(n)) if n > c => {
            let asset = pick_platform_asset(&latest.assets);
            UpdateStatus::Available(UpdateInfo {
                release_url: latest.html_url,
                release_name: latest
                    .name
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| format!("v{tag}")),
                latest_version: tag,
                published_at: latest.published_at.unwrap_or_default(),
                current_version: current,
                asset,
            })
        }
        (_, _) => UpdateStatus::UpToDate { current },
    }
}

/// The release suffix produced by `.github/workflows/release.yml` for the
/// platform we are currently running on. `None` means no auto-download will
/// be available (rare hosts, fallback to opening the release page).
fn platform_suffix() -> Option<&'static str> {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        Some("windows-x86_64.exe")
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some("macos-aarch64.dmg")
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some("macos-x86_64.dmg")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x86_64.tar.gz")
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some("linux-aarch64.tar.gz")
    } else {
        None
    }
}

fn pick_platform_asset(assets: &[AssetDto]) -> Option<UpdateAsset> {
    let suffix = platform_suffix()?;
    assets.iter().find_map(|asset| {
        let digest = asset.digest.as_deref()?;
        if !asset.name.ends_with(suffix)
            || asset.size == 0
            || asset.size > MAX_ASSET_BYTES
            || !is_trusted_asset_url(&asset.browser_download_url)
            || parse_sha256_digest(digest).is_err()
        {
            return None;
        }
        Some(UpdateAsset {
            url: asset.browser_download_url.clone(),
            name: asset.name.clone(),
            size: asset.size,
            digest: digest.to_owned(),
        })
    })
}

#[derive(Debug, Deserialize)]
struct ReleaseDto {
    tag_name: String,
    name: Option<String>,
    html_url: String,
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Debug, Deserialize)]
struct AssetDto {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

fn fetch_latest() -> Result<ReleaseDto> {
    let url = format!("https://api.github.com/repos/{REPO_OWNER}/{REPO_NAME}/releases/latest");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(8)))
        .user_agent(USER_AGENT)
        .https_only(true)
        .build()
        .into();
    let mut response = agent
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .call()
        .with_context(|| format!("GET {url}"))?;
    let release: ReleaseDto = response
        .body_mut()
        .read_json()
        .context("parsing /releases/latest JSON")?;
    if release.draft || release.prerelease {
        return Err(anyhow!("only stable releases are considered for update"));
    }
    Ok(release)
}

/// Open a downloaded file with the OS default handler.
///
/// On Windows we directly spawn an `.exe` instead of routing through
/// `cmd /C start` to avoid any chance of shell interpretation of the path.
/// For anything else (or non-`.exe` paths, future-proofing) we fall back to
/// the `start` shell built-in. macOS uses `open`, Linux uses `xdg-open`.
pub fn open_path(path: &Path) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        let is_exe = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.eq_ignore_ascii_case("exe"))
            .unwrap_or(false);
        if is_exe {
            std::process::Command::new(path).spawn()?;
        } else {
            // No shell parsing - every argument is passed straight through
            // to CreateProcess, with Rust quoting any embedded whitespace.
            std::process::Command::new("explorer.exe")
                .arg(path)
                .spawn()?;
        }
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
    }
    Ok(())
}

/// Open the release page in the system's default browser.
pub fn open_release_page(info: &UpdateInfo) -> Result<()> {
    if !is_trusted_release_url(&info.release_url) {
        bail!("refusing a release page outside the official GitHub repository");
    }
    Ok(webbrowser::open(&info.release_url)?)
}

/// Snooze duration applied when the user clicks "Later".
pub const SNOOZE_DURATION_SECS: i64 = 60 * 60 * 24 * 7; // 7 days

#[cfg(test)]
mod tests;
