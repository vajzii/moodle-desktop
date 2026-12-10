//! In-app GitHub Releases auto-updater with platform asset matching and SHA-256 verification.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use serde::Deserialize;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/vajzii/moodle-desktop/releases/latest";

#[derive(Debug, Clone)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct UpdateRelease {
    pub version: String,
    pub html_url: String,
    pub body: String,
    pub published_at: String,
    pub installer_asset: Option<ReleaseAsset>,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub enum UpdateStatus {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available(UpdateRelease),
    Downloading {
        version: String,
        filename: String,
    },
    Downloaded {
        version: String,
        path: PathBuf,
        sha256_verified: bool,
    },
    Error(String),
}

#[derive(Debug, Deserialize)]
struct GithubReleaseDto {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    published_at: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAssetDto>,
}

#[derive(Debug, Deserialize)]
struct GithubAssetDto {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// Stateless service for checking GitHub Releases, downloading platform installers,
/// and verifying SHA-256 checksums against `SHA256SUMS.txt`.
pub struct UpdateService;

impl UpdateService {
    fn build_http() -> Result<reqwest::Client> {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent(format!("MoodleDesktop/{CURRENT_VERSION}"))
            .build()
            .context("Failed to initialize HTTP client for updater")
    }

    /// Queries GitHub Releases for the latest stable release.
    /// Returns `Ok(Some(release))` if a newer version is available, or `Ok(None)` if up to date.
    pub async fn check_for_updates() -> Result<Option<UpdateRelease>> {
        let http = Self::build_http()?;
        let resp = http
            .get(GITHUB_LATEST_RELEASE_URL)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .context("Could not reach GitHub Releases")?;

        if resp.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !resp.status().is_success() {
            return Err(anyhow!(
                "GitHub Releases returned HTTP {}",
                resp.status().as_u16()
            ));
        }

        let dto: GithubReleaseDto = resp
            .json()
            .await
            .context("Failed to parse GitHub release metadata")?;

        if dto.draft || dto.prerelease {
            return Ok(None);
        }

        let latest_version = dto.tag_name.trim_start_matches('v').to_string();
        if !is_newer_version(CURRENT_VERSION, &latest_version) {
            return Ok(None);
        }

        let assets: Vec<ReleaseAsset> = dto
            .assets
            .into_iter()
            .map(|a| ReleaseAsset {
                name: a.name,
                browser_download_url: a.browser_download_url,
                size: a.size,
            })
            .collect();

        let checksums_url = assets
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("SHA256SUMS.txt"))
            .map(|a| a.browser_download_url.clone());

        let installer_asset = select_platform_asset(&assets, current_os_tag(), current_arch_tag());

        Ok(Some(UpdateRelease {
            version: latest_version,
            html_url: dto.html_url,
            body: dto.body,
            published_at: dto.published_at,
            installer_asset,
            checksums_url,
        }))
    }

    /// Downloads the matched platform installer into `target_dir` and verifies its SHA-256
    /// checksum when `SHA256SUMS.txt` is published on the release.
    pub async fn download_update(
        release: &UpdateRelease,
        target_dir: &Path,
    ) -> Result<(PathBuf, bool)> {
        let asset = release
            .installer_asset
            .as_ref()
            .ok_or_else(|| anyhow!("No matching installer asset found for this platform"))?;

        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(300))
            .user_agent(format!("MoodleDesktop/{CURRENT_VERSION}"))
            .build()
            .context("Failed to initialize HTTP client for download")?;

        let resp = http
            .get(&asset.browser_download_url)
            .send()
            .await
            .context("Network error downloading update installer")?;

        if !resp.status().is_success() {
            return Err(anyhow!(
                "Update download failed with HTTP {}",
                resp.status().as_u16()
            ));
        }

        let bytes = resp
            .bytes()
            .await
            .context("Failed reading update installer bytes")?;

        if bytes.is_empty() {
            return Err(anyhow!("Downloaded update file is empty"));
        }

        let mut sha256_verified = false;
        if let Some(sums_url) = &release.checksums_url {
            if let Ok(sums_resp) = http.get(sums_url).send().await {
                if sums_resp.status().is_success() {
                    if let Ok(sums_text) = sums_resp.text().await {
                        if let Some(expected) = parse_sha256_for_file(&sums_text, &asset.name) {
                            let actual = sha256_hex(&bytes);
                            if !actual.eq_ignore_ascii_case(&expected) {
                                return Err(anyhow!(
                                    "SHA-256 checksum mismatch for {} (expected {}, got {})",
                                    asset.name,
                                    expected,
                                    actual
                                ));
                            }
                            sha256_verified = true;
                        }
                    }
                }
            }
        }

        tokio::fs::create_dir_all(target_dir)
            .await
            .context("Failed to create updates directory")?;

        let dest_path = target_dir.join(&asset.name);
        tokio::fs::write(&dest_path, &bytes)
            .await
            .with_context(|| format!("Failed to write update file to {}", dest_path.display()))?;

        Ok((dest_path, sha256_verified))
    }

    /// Launches the downloaded installer (or reveals the archive on Linux).
    pub fn launch_installer(path: &Path) -> Result<()> {
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new(path)
                .spawn()
                .with_context(|| format!("Failed to launch installer {}", path.display()))?;
            Ok(())
        }
        #[cfg(target_os = "macos")]
        {
            open::that(path)
                .with_context(|| format!("Failed to open macOS package {}", path.display()))?;
            Ok(())
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let target = if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("deb"))
                .unwrap_or(false)
            {
                path.to_path_buf()
            } else {
                path.parent().unwrap_or(path).to_path_buf()
            };
            open::that(&target)
                .with_context(|| format!("Failed to open update location {}", target.display()))?;
            Ok(())
        }
    }
}

pub fn current_os_tag() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else {
        "linux"
    }
}

pub fn current_arch_tag() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    }
}

pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let clean = version
        .trim()
        .trim_start_matches('v')
        .split('-')
        .next()
        .unwrap_or("");
    let mut parts = clean.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, candidate: &str) -> bool {
    match (parse_semver(current), parse_semver(candidate)) {
        (Some(cur), Some(cand)) => cand > cur,
        _ => false,
    }
}

pub fn select_platform_asset(
    assets: &[ReleaseAsset],
    os_tag: &str,
    arch_tag: &str,
) -> Option<ReleaseAsset> {
    let lower_match = |predicate: &dyn Fn(&str) -> bool| -> Option<ReleaseAsset> {
        assets
            .iter()
            .find(|a| predicate(&a.name.to_ascii_lowercase()))
            .cloned()
    };

    match os_tag {
        "windows" => lower_match(&|n| n.contains("windows") && n.contains(arch_tag) && n.ends_with("setup.exe"))
            .or_else(|| lower_match(&|n| n.contains("windows") && n.ends_with("setup.exe")))
            .or_else(|| lower_match(&|n| n.contains("windows") && n.ends_with(".exe"))),
        "macos" => lower_match(&|n| n.contains("macos") && n.contains("universal") && n.ends_with(".pkg"))
            .or_else(|| lower_match(&|n| n.contains("macos") && n.contains(arch_tag) && n.ends_with(".pkg")))
            .or_else(|| lower_match(&|n| n.contains("macos") && n.contains("universal") && n.ends_with(".dmg")))
            .or_else(|| lower_match(&|n| n.contains("macos") && n.contains(arch_tag) && n.ends_with(".dmg")))
            .or_else(|| lower_match(&|n| n.contains("macos") && n.ends_with(".pkg"))),
        _ => {
            let prefer_deb = Path::new("/usr/bin/dpkg").exists();
            if prefer_deb {
                lower_match(&|n| n.contains("linux") && n.contains(arch_tag) && n.ends_with(".deb"))
                    .or_else(|| {
                        lower_match(&|n| {
                            n.contains("linux") && n.contains(arch_tag) && n.ends_with(".tar.gz")
                        })
                    })
            } else {
                lower_match(&|n| {
                    n.contains("linux") && n.contains(arch_tag) && n.ends_with(".tar.gz")
                })
                .or_else(|| {
                    lower_match(&|n| n.contains("linux") && n.contains(arch_tag) && n.ends_with(".deb"))
                })
            }
        }
    }
}

pub fn parse_sha256_for_file(checksums_text: &str, filename: &str) -> Option<String> {
    for line in checksums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        let base = name.rsplit('/').next().unwrap_or(name);
        if base.eq_ignore_ascii_case(filename) && hash.len() == 64 {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Pure-Rust FIPS 180-4 SHA-256 digest encoded as lowercase hex (zero external crypto C deps).
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 64];
    for chunk in padded.chunks_exact(64) {
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut out, "{word:08x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sha256_nist_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn test_semver_comparison() {
        assert!(is_newer_version("0.2.0", "1.0.0"));
        assert!(is_newer_version("v0.2.0", "v0.2.1"));
        assert!(!is_newer_version("1.0.0", "1.0.0"));
        assert!(!is_newer_version("1.0.0", "0.9.9"));
    }

    #[test]
    fn test_platform_asset_selection_and_checksum_parse() {
        let assets = vec![
            ReleaseAsset {
                name: "moodle-desktop-windows-x64-setup.exe".into(),
                browser_download_url: "https://example.com/win-setup.exe".into(),
                size: 5_000_000,
            },
            ReleaseAsset {
                name: "moodle-desktop-macos-universal-installer.pkg".into(),
                browser_download_url: "https://example.com/mac.pkg".into(),
                size: 4_000_000,
            },
            ReleaseAsset {
                name: "moodle-desktop-linux-arm64-installer.tar.gz".into(),
                browser_download_url: "https://example.com/linux-arm64.tar.gz".into(),
                size: 6_000_000,
            },
        ];

        assert_eq!(
            select_platform_asset(&assets, "windows", "x64")
                .unwrap()
                .name,
            "moodle-desktop-windows-x64-setup.exe"
        );
        assert_eq!(
            select_platform_asset(&assets, "macos", "arm64")
                .unwrap()
                .name,
            "moodle-desktop-macos-universal-installer.pkg"
        );
        assert_eq!(
            select_platform_asset(&assets, "linux", "arm64")
                .unwrap()
                .name,
            "moodle-desktop-linux-arm64-installer.tar.gz"
        );

        let sums = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  dist/moodle-desktop-windows-x64-setup.exe\n";
        assert_eq!(
            parse_sha256_for_file(sums, "moodle-desktop-windows-x64-setup.exe").as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
    }
}
