//! Semantic version + release-channel comparison and GitHub Releases parsing.
//! Pure functions only; the app performs the actual WinHTTP request.

use crate::config::UpdateChannel;
use crate::error::{CoreError, Result};
use serde::Deserialize;
use std::cmp::Ordering;

pub const GITHUB_REPO: &str = "jasperxu3/paw-cursor";
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/jasperxu3/paw-cursor/releases?per_page=20";
pub const RELEASES_PAGE_URL: &str = "https://github.com/jasperxu3/paw-cursor/releases";
pub const CURRENT_VERSION: &str = "1.4.0";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub prerelease: Vec<String>,
}

impl Version {
    pub fn parse(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        let trimmed = trimmed.strip_prefix('v').or_else(|| trimmed.strip_prefix('V')).unwrap_or(trimmed);
        let (core, build) = match trimmed.split_once('+') {
            Some((core, build)) => {
                if build.is_empty() || !build.split('.').all(|part| !part.is_empty()) {
                    return None;
                }
                (core, Some(build))
            }
            None => (trimmed, None),
        };
        let _ = build;
        let (core, pre) = match core.split_once('-') {
            Some((core, pre)) => {
                if pre.is_empty() {
                    return None;
                }
                (core, Some(pre))
            }
            None => (core, None),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse::<u64>().ok()?;
        let minor = parts.next()?.parse::<u64>().ok()?;
        let patch = parts.next()?.parse::<u64>().ok()?;
        if parts.next().is_some() {
            return None;
        }
        let prerelease = match pre {
            Some(pre) => {
                let mut tokens = Vec::new();
                for token in pre.split('.') {
                    if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                        return None;
                    }
                    tokens.push(token.to_string());
                }
                tokens
            }
            None => Vec::new(),
        };
        Some(Self {
            major,
            minor,
            patch,
            prerelease,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.prerelease.is_empty()
    }
}

fn compare_prerelease_identifier(a: &str, b: &str) -> Ordering {
    match (a.parse::<u64>(), b.parse::<u64>()) {
        (Ok(na), Ok(nb)) => na.cmp(&nb),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => a.cmp(b),
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| {
                // No prerelease > any prerelease (SemVer 2.0).
                match (self.prerelease.is_empty(), other.prerelease.is_empty()) {
                    (true, false) => Ordering::Greater,
                    (false, true) => Ordering::Less,
                    (true, true) => Ordering::Equal,
                    (false, false) => {
                        for (left, right) in self.prerelease.iter().zip(other.prerelease.iter()) {
                            let ord = compare_prerelease_identifier(left, right);
                            if ord != Ordering::Equal {
                                return ord;
                            }
                        }
                        self.prerelease.len().cmp(&other.prerelease.len())
                    }
                }
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Returns true only when a release on the selected channel is strictly newer.
/// Stable ignores prereleases; Beta accepts them.
pub fn is_update_available(current: &str, latest: &str, channel: UpdateChannel) -> bool {
    let (Some(current), Some(latest)) = (Version::parse(current), Version::parse(latest)) else {
        return false;
    };
    if channel == UpdateChannel::Stable && latest.is_prerelease() {
        return false;
    }
    latest > current
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub html_url: String,
    pub prerelease: bool,
    pub draft: bool,
}

impl ReleaseInfo {
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.tag_name)
    }

    pub fn download_url(&self) -> String {
        if self.html_url.trim().is_empty() {
            RELEASES_PAGE_URL.to_string()
        } else {
            self.html_url.clone()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateDecision {
    UpToDate,
    Available { version: String, url: String },
}

/// Pick the highest eligible release for the channel and compare with current.
pub fn decide_update(
    current: &str,
    releases: &[ReleaseInfo],
    channel: UpdateChannel,
) -> UpdateDecision {
    let Some(current_version) = Version::parse(current) else {
        return UpdateDecision::UpToDate;
    };
    let best = releases
        .iter()
        .filter(|release| !release.draft)
        .filter(|release| channel == UpdateChannel::Beta || !release.prerelease)
        .filter_map(|release| release.version().map(|version| (version, release)))
        .filter(|(version, _)| {
            if channel == UpdateChannel::Stable && version.is_prerelease() {
                return false;
            }
            *version > current_version
        })
        .max_by(|(left, _), (right, _)| left.cmp(right));
    match best {
        Some((_, release)) => {
            let tag = release.tag_name.trim();
            let version = if let Some(rest) = tag.strip_prefix('v').or_else(|| tag.strip_prefix('V')) {
                format!("v{rest}")
            } else {
                format!("v{tag}")
            };
            UpdateDecision::Available {
                version,
                url: release.download_url(),
            }
        }
        None => UpdateDecision::UpToDate,
    }
}

#[derive(Deserialize)]
struct RawRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
}

pub fn parse_releases_json(bytes: &[u8]) -> Result<Vec<ReleaseInfo>> {
    let raw: Vec<RawRelease> = serde_json::from_slice(bytes)
        .map_err(|err| CoreError::new(format!("GitHub Releases JSON invalid: {err}")))?;
    Ok(raw
        .into_iter()
        .filter(|release| !release.tag_name.trim().is_empty())
        .map(|release| ReleaseInfo {
            tag_name: release.tag_name,
            html_url: release.html_url,
            prerelease: release.prerelease,
            draft: release.draft,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semver_versions_and_rejects_garbage() {
        let version = Version::parse("v1.4.0").unwrap();
        assert_eq!((version.major, version.minor, version.patch), (1, 4, 0));
        assert!(!version.is_prerelease());
        let pre = Version::parse("1.5.0-beta.2+build.7").unwrap();
        assert_eq!(pre.prerelease, vec!["beta", "2"]);
        assert!(pre.is_prerelease());
        for bad in ["", "v", "1.2", "1.2.3.4", "1.a.3", "1.2.3-", "1.2.3+", "abc"] {
            assert!(Version::parse(bad).is_none(), "expected `{bad}` rejected");
        }
        assert!(Version::parse("10.0.0") > Version::parse("2.9.9"));
        assert!(Version::parse("1.4.0") > Version::parse("1.4.0-rc.1"));
        assert!(Version::parse("1.4.0-beta.2") > Version::parse("1.4.0-beta.1"));
        assert!(Version::parse("1.4.0-beta.10") > Version::parse("1.4.0-beta.2"));
        assert!(Version::parse("1.4.0-beta.1") > Version::parse("1.4.0-beta"));
    }

    #[test]
    fn stable_and_beta_channels_compare_differently() {
        assert!(is_update_available("1.4.0", "v1.5.0", UpdateChannel::Stable));
        assert!(is_update_available("1.4.0", "v1.5.0", UpdateChannel::Beta));
        assert!(!is_update_available("1.4.0", "v1.4.0", UpdateChannel::Stable));
        assert!(!is_update_available("1.4.0", "v1.4.0", UpdateChannel::Beta));
        assert!(!is_update_available("1.4.0", "v1.4.1-beta.1", UpdateChannel::Stable));
        assert!(is_update_available("1.4.0", "v1.4.1-beta.1", UpdateChannel::Beta));
        assert!(is_update_available("1.5.0-beta.1", "v1.5.0", UpdateChannel::Stable));
        assert!(!is_update_available("1.5.0", "v1.5.0-beta.2", UpdateChannel::Beta));
        assert!(!is_update_available("bad", "v9.9.9", UpdateChannel::Beta));
    }

    #[test]
    fn parses_github_releases_json_and_picks_by_channel() {
        let json = br#"[
            {"tag_name":"v1.5.0-beta.1","html_url":"https://github.com/jasperxu3/paw-cursor/releases/tag/v1.5.0-beta.1","prerelease":true,"draft":false},
            {"tag_name":"v1.4.2","html_url":"https://github.com/jasperxu3/paw-cursor/releases/tag/v1.4.2","prerelease":false,"draft":false},
            {"tag_name":"v1.9.0","html_url":"https://bad","prerelease":false,"draft":true},
            {"tag_name":"v1.4.0","html_url":"https://old","prerelease":false,"draft":false}
        ]"#;
        let releases = parse_releases_json(json).unwrap();
        assert_eq!(releases.len(), 4);
        assert_eq!(
            decide_update("1.4.0", &releases, UpdateChannel::Stable),
            UpdateDecision::Available {
                version: "v1.4.2".into(),
                url: "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.4.2".into()
            }
        );
        assert_eq!(
            decide_update("1.4.0", &releases, UpdateChannel::Beta),
            UpdateDecision::Available {
                version: "v1.5.0-beta.1".into(),
                url: "https://github.com/jasperxu3/paw-cursor/releases/tag/v1.5.0-beta.1".into()
            }
        );
        assert_eq!(
            decide_update("1.4.2", &releases, UpdateChannel::Stable),
            UpdateDecision::UpToDate
        );
        assert!(parse_releases_json(b"not json").is_err());
        let release = releases[0].clone();
        assert_eq!(release.version().unwrap(), Version::parse("1.5.0-beta.1").unwrap());
        assert_eq!(
            ReleaseInfo {
                tag_name: "v1.0.0".into(),
                html_url: String::new(),
                prerelease: false,
                draft: false,
            }
            .download_url(),
            RELEASES_PAGE_URL
        );
    }
}
