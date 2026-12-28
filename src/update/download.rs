use super::{UpdateAsset, UpdateInfo, USER_AGENT};
use anyhow::{anyhow, bail, Context, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub(super) const MAX_ASSET_BYTES: u64 = 256 * 1024 * 1024;
pub(super) const RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/DylanBricar/ShinyCounter/releases/download/";

const RELEASE_PAGE_PREFIX: &str = "https://github.com/DylanBricar/ShinyCounter/releases/";

pub(super) fn download_asset(info: &UpdateInfo, on_progress: impl Fn(u8)) -> Result<PathBuf> {
    let asset = info
        .asset
        .as_ref()
        .ok_or_else(|| anyhow!("no platform-matching asset in this release"))?;
    validate_asset(asset)?;
    let dir = dirs::download_dir()
        .or_else(dirs::cache_dir)
        .unwrap_or_else(std::env::temp_dir);
    let file_name = safe_asset_file_name(&asset.name);
    let target_path = dir.join(&file_name);
    // Write to a `.partial` sidecar so a stale or locked target file can't
    // wedge the download. We rename atomically on success.
    let tmp_path = dir.join(format!("{file_name}.partial"));
    let _ = std::fs::remove_file(&tmp_path);

    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_global(Some(Duration::from_secs(180)))
        .user_agent(USER_AGENT)
        .https_only(true)
        .build()
        .into();
    let mut response = agent
        .get(&asset.url)
        .header("Accept", "application/octet-stream")
        .call()
        .with_context(|| format!("GET {}", asset.url))?;

    let mut reader = response.body_mut().as_reader();
    write_verified_download(&mut reader, &tmp_path, asset, &on_progress)?;
    // Replace any existing copy. If the destination is locked (e.g. the user
    // is currently running it), keep the `.partial` file with a numeric
    // suffix so the download isn't lost.
    let _ = std::fs::remove_file(&target_path);
    if let Err(_e) = std::fs::rename(&tmp_path, &target_path) {
        // Fallback: timestamped name in the same directory.
        let stem = target_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("shiny-counter-update");
        let ext = target_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let alt = if ext.is_empty() {
            target_path.with_file_name(format!("{stem}-{stamp}"))
        } else {
            target_path.with_file_name(format!("{stem}-{stamp}.{ext}"))
        };
        std::fs::rename(&tmp_path, &alt)
            .with_context(|| format!("renaming partial to {}", alt.display()))?;
        return Ok(alt);
    }
    Ok(target_path)
}

pub(super) fn write_verified_download<R: Read>(
    reader: &mut R,
    path: &Path,
    asset: &UpdateAsset,
    on_progress: &impl Fn(u8),
) -> Result<()> {
    let result = (|| {
        let mut file =
            std::fs::File::create(path).with_context(|| format!("creating {}", path.display()))?;
        copy_verified(reader, &mut file, asset, on_progress)?;
        file.sync_all()
            .with_context(|| format!("syncing {}", path.display()))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

pub(super) fn copy_verified<R: Read, W: Write>(
    reader: &mut R,
    writer: &mut W,
    asset: &UpdateAsset,
    on_progress: &impl Fn(u8),
) -> Result<()> {
    let expected = parse_sha256_digest(&asset.digest)?;
    let mut buf = vec![0_u8; 64 * 1024];
    let mut downloaded = 0_u64;
    let mut last_pct = 0_u8;
    let mut hasher = Sha256::new();
    loop {
        let bytes_read = reader.read(&mut buf)?;
        if bytes_read == 0 {
            break;
        }
        downloaded = downloaded
            .checked_add(bytes_read as u64)
            .ok_or_else(|| anyhow!("download size overflow"))?;
        if downloaded > asset.size {
            bail!("download exceeded declared size of {} bytes", asset.size);
        }
        writer.write_all(&buf[..bytes_read])?;
        hasher.update(&buf[..bytes_read]);
        let progress = ((downloaded.saturating_mul(100)) / asset.size).min(99) as u8;
        if progress != last_pct {
            on_progress(progress);
            last_pct = progress;
        }
    }
    writer.flush()?;
    if downloaded != asset.size {
        bail!("downloaded {downloaded} bytes, expected {}", asset.size);
    }
    let actual: [u8; 32] = hasher.finalize().into();
    if actual != expected {
        bail!("downloaded asset failed SHA-256 verification");
    }
    on_progress(100);
    Ok(())
}

pub(super) fn validate_asset(asset: &UpdateAsset) -> Result<()> {
    if asset.size == 0 || asset.size > MAX_ASSET_BYTES {
        bail!("asset size {} is outside the accepted range", asset.size);
    }
    if !is_trusted_asset_url(&asset.url) {
        bail!("refusing an update asset outside the official GitHub repository");
    }
    parse_sha256_digest(&asset.digest)?;
    Ok(())
}

pub(super) fn is_trusted_asset_url(url: &str) -> bool {
    has_clean_prefix(url, RELEASE_DOWNLOAD_PREFIX)
}

pub(super) fn is_trusted_release_url(url: &str) -> bool {
    has_clean_prefix(url, RELEASE_PAGE_PREFIX)
}

fn has_clean_prefix(url: &str, prefix: &str) -> bool {
    url.starts_with(prefix)
        && !url
            .chars()
            .any(|c| c.is_ascii_control() || c.is_whitespace())
}

pub(super) fn parse_sha256_digest(digest: &str) -> Result<[u8; 32]> {
    let hex = digest
        .strip_prefix("sha256:")
        .ok_or_else(|| anyhow!("release asset has no SHA-256 digest"))?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("release asset has a malformed SHA-256 digest");
    }
    let mut bytes = [0_u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        let offset = index * 2;
        *byte = u8::from_str_radix(&hex[offset..offset + 2], 16)
            .context("release asset has a malformed SHA-256 digest")?;
    }
    Ok(bytes)
}

pub(super) fn safe_asset_file_name(name: &str) -> String {
    let leaf = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = leaf
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(|c| c == '.' || c == ' ').to_string();
    if cleaned.is_empty() {
        "shiny-counter-update".to_string()
    } else {
        cleaned
    }
}
