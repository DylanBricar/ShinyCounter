use super::download::*;
use super::*;
use std::io::Cursor;

fn release(tag: &str) -> ReleaseDto {
    ReleaseDto {
        tag_name: tag.to_string(),
        name: Some(tag.to_string()),
        html_url: "https://example".into(),
        published_at: None,
        draft: false,
        prerelease: false,
        assets: vec![],
    }
}

#[test]
fn decide_returns_available_when_remote_is_newer() {
    let cur = env!("CARGO_PKG_VERSION");
    let mut sv = semver::Version::parse(cur).unwrap();
    sv.patch += 1;
    match decide(release(&format!("v{sv}"))) {
        UpdateStatus::Available(info) => assert_eq!(info.latest_version, sv.to_string()),
        other => panic!("expected Available, got {other:?}"),
    }
}

#[test]
fn decide_returns_uptodate_when_remote_is_same_or_older() {
    let cur = env!("CARGO_PKG_VERSION");
    match decide(release(&format!("v{cur}"))) {
        UpdateStatus::UpToDate { current } => assert_eq!(current, cur),
        other => panic!("expected UpToDate, got {other:?}"),
    }
}

#[test]
fn pick_asset_matches_platform_suffix() {
    let assets = vec![
        AssetDto {
            name: "ShinyCounter-1.2.3-linux-x86_64.tar.gz".into(),
            browser_download_url: format!(
                "{RELEASE_DOWNLOAD_PREFIX}v1.2.3/ShinyCounter-1.2.3-linux-x86_64.tar.gz"
            ),
            size: 10,
            digest: Some(
                "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(),
            ),
        },
        AssetDto {
            name: "ShinyCounter-1.2.3-windows-x86_64.exe".into(),
            browser_download_url: format!(
                "{RELEASE_DOWNLOAD_PREFIX}v1.2.3/ShinyCounter-1.2.3-windows-x86_64.exe"
            ),
            size: 20,
            digest: Some(
                "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(),
            ),
        },
        AssetDto {
            name: "ShinyCounter-1.2.3-macos-aarch64.dmg".into(),
            browser_download_url: format!(
                "{RELEASE_DOWNLOAD_PREFIX}v1.2.3/ShinyCounter-1.2.3-macos-aarch64.dmg"
            ),
            size: 30,
            digest: Some(
                "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(),
            ),
        },
    ];
    let picked = pick_platform_asset(&assets);
    if let Some(s) = platform_suffix() {
        let p = picked.expect("expected an asset for this host");
        assert!(p.name.ends_with(s), "got {}", p.name);
    }
}

#[test]
fn safe_asset_file_name_strips_paths_and_unsafe_chars() {
    assert_eq!(
        safe_asset_file_name("../nested\\ShinyCounter-1.2.3.exe"),
        "ShinyCounter-1.2.3.exe"
    );
    assert_eq!(safe_asset_file_name("...\u{0000}"), "_");
    assert_eq!(safe_asset_file_name("../"), "shiny-counter-update");
}

#[test]
fn sha256_digest_must_match_downloaded_bytes() {
    let digest = "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
    assert!(verify_sha256(b"hello", digest).is_ok());
    assert!(verify_sha256(b"tampered", digest).is_err());
}

#[test]
fn sha256_digest_rejects_unknown_or_malformed_algorithms() {
    assert!(verify_sha256(b"hello", "sha512:abcd").is_err());
    assert!(verify_sha256(b"hello", "sha256:not-hex").is_err());
}

#[test]
fn asset_validation_rejects_untrusted_or_invalid_metadata() {
    let valid = test_asset(5, valid_digest());
    assert!(validate_asset(&valid).is_ok());
    let mut maximum_size = valid.clone();
    maximum_size.size = MAX_ASSET_BYTES;
    assert!(validate_asset(&maximum_size).is_ok());

    let mut foreign_host = valid.clone();
    foreign_host.url = "https://example.com/ShinyCounter.exe".into();
    assert!(validate_asset(&foreign_host).is_err());

    let mut lookalike_path = valid.clone();
    lookalike_path.url =
        "https://github.com/DylanBricar/ShinyCounter/releases/download.evil/v1/test.bin".into();
    assert!(validate_asset(&lookalike_path).is_err());

    let mut whitespace = valid.clone();
    whitespace.url.push('\n');
    assert!(validate_asset(&whitespace).is_err());

    let mut empty = valid.clone();
    empty.size = 0;
    assert!(validate_asset(&empty).is_err());

    let mut oversized = valid.clone();
    oversized.size = MAX_ASSET_BYTES + 1;
    assert!(validate_asset(&oversized).is_err());

    let mut malformed_digest = valid;
    malformed_digest.digest = "sha256:not-a-digest".into();
    assert!(validate_asset(&malformed_digest).is_err());
}

#[test]
fn production_download_writer_accepts_only_the_declared_verified_body() {
    let path = temporary_test_path("verified");
    let asset = test_asset(
        5,
        "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    );
    let mut reader = Cursor::new(b"hello");

    write_verified_download(&mut reader, &path, &asset, &|_| {})
        .expect("valid body should be persisted");

    assert_eq!(std::fs::read(&path).expect("verified file"), b"hello");
    let _ = std::fs::remove_file(path);
}

#[test]
fn production_download_writer_removes_short_long_and_tampered_partials() {
    let cases = [
        ("short", b"hell".as_slice(), 5, valid_digest()),
        ("long", b"hello!".as_slice(), 5, valid_digest()),
        (
            "tampered",
            b"hello".as_slice(),
            5,
            "sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ),
    ];

    for (label, body, size, digest) in cases {
        let path = temporary_test_path(label);
        let asset = test_asset(size, digest);
        let mut reader = Cursor::new(body);

        assert!(write_verified_download(&mut reader, &path, &asset, &|_| {}).is_err());
        assert!(!path.exists(), "partial file survived the {label} case");
    }
}

fn test_asset(size: u64, digest: &str) -> UpdateAsset {
    UpdateAsset {
        url: format!("{RELEASE_DOWNLOAD_PREFIX}v1.2.3/test.bin"),
        name: "test.bin".into(),
        size,
        digest: digest.into(),
    }
}

fn valid_digest() -> &'static str {
    "sha256:2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
}

fn temporary_test_path(label: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock should be after Unix epoch")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "shiny-counter-{label}-{}-{nonce}.partial",
        std::process::id()
    ))
}

fn verify_sha256(bytes: &[u8], digest: &str) -> Result<()> {
    let asset = UpdateAsset {
        url: String::new(),
        name: String::new(),
        size: bytes.len() as u64,
        digest: digest.to_owned(),
    };
    copy_verified(
        &mut std::io::Cursor::new(bytes),
        &mut std::io::sink(),
        &asset,
        &|_| {},
    )
}

#[test]
fn a_digest_with_multibyte_or_signed_text_is_an_error_not_a_crash() {
    let multibyte = format!("sha256:a{}{}", "é", "0".repeat(61));
    let signed = format!("sha256:{}", "+1".repeat(32));
    assert!(parse_sha256_digest(&multibyte).is_err());
    assert!(parse_sha256_digest(&signed).is_err());
}

#[test]
fn only_the_official_release_page_can_be_opened() {
    use super::download::is_trusted_release_url;
    assert!(is_trusted_release_url(
        "https://github.com/DylanBricar/ShinyCounter/releases/tag/v1.0.0"
    ));
    for url in [
        "https://example.com/DylanBricar/ShinyCounter/releases/tag/v1",
        "file:///Applications",
        "https://github.com/DylanBricar/ShinyCounter/releases/ x",
    ] {
        assert!(!is_trusted_release_url(url), "{url}");
    }
}
