// SPDX-License-Identifier: GPL-3.0-or-later
//! App updates from GitHub Releases, with a Stable or Beta channel.
//!
//! - Package installs (/usr/bin, from the AUR) are updated by pacman: we only show the command.
//! - User installs (~/.local/bin) update in place: download, verify the minisign signature of the
//!   checksum file and the SHA-256 checksum, run the new build's `--self-test --quick`, keep the old
//!   one as `.prev`, then swap. A release without a signature is "not available yet".
//! - Game-fix files are separate and never need an app update (signed fix updates arrive in 0.2.0).
//!
//! Network access goes through `curl`. While the repository is private, `curl` can't see it, so
//! the GitHub CLI (`gh`, if installed and signed in) is used instead.

use crate::fsutil::atomic_write;
use crate::install::{Manifest, GUI_BIN};
use crate::manage::{read_json, write_json};
use crate::paths::Paths;
use crate::sys;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const REPO: &str = "Matt-B-007/CachyPlay";
const NET_TIMEOUT: Duration = Duration::from_secs(20);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Stable,
    Beta,
}

/// Until you pick a channel, a beta build follows Beta (otherwise it would never see the next beta)
/// and a stable build follows Stable.
pub fn default_channel() -> Channel {
    if crate::VERSION.contains('-') {
        Channel::Beta
    } else {
        Channel::Stable
    }
}

impl Default for Channel {
    fn default() -> Self {
        default_channel()
    }
}

mod settings;
pub use settings::*;
mod releases;
pub use releases::*;
mod check;
pub use check::*;
mod install;
pub use install::*;
mod rollback;
pub use rollback::*;

/// A version like `0.1.0` or `0.1.0-beta.2`, compared by the semver rules (a release sorts after
/// its own betas, and beta.10 after beta.2).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub semver::Version);

impl Version {
    pub fn parse(s: &str) -> Option<Version> {
        semver::Version::parse(s.trim().trim_start_matches('v'))
            .ok()
            .map(Version)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Release {
    pub tag: String,
    pub prerelease: bool,
    pub notes: String,
    pub page: String,
    /// Name of the Linux build attached to the release, if any.
    pub asset: Option<String>,
    pub asset_url: Option<String>,
    pub sums_url: Option<String>,
    /// The minisign signature of the checksum file. Without it the release isn't offered.
    pub sig_url: Option<String>,
    /// A fix pack attached to the release (cachyplay-fixes.zip), listed in the checksum file.
    pub fixes_url: Option<String>,
}

/// How this copy of CachyPlay gets updated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallKind {
    /// ~/.local/bin: CachyPlay updates itself.
    User,
    /// /usr/bin: pacman/paru updates it.
    Package,
    /// Running from a build or download folder.
    NotInstalled,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateStatus {
    pub current: String,
    pub channel: Channel,
    pub kind: InstallKind,
    pub latest: Option<Release>,
    pub available: bool,
    /// For package installs: the command that updates CachyPlay.
    pub command: Option<String>,
    pub can_roll_back: bool,
    pub error: Option<String>,
    /// On Stable with nothing newer there: a newer beta, offered with a "switch to Beta" button.
    pub newer_beta: Option<Release>,
    /// GitHub answered, but no CachyPlay release has been published yet.
    pub no_releases: bool,
    /// Channel set to Stable while running a beta that's newer than the newest stable: that
    /// stable version, offered with a "Switch to Stable now" button (it's an older version).
    pub stable_now: Option<Release>,
    /// The newest release is one you chose to skip: it isn't offered (`available` is false).
    pub skipped: bool,
    /// When CachyPlay last asked GitHub (RFC 3339, local time).
    pub last_checked: Option<String>,
}

pub fn install_kind(paths: &Paths) -> InstallKind {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|e| fs::canonicalize(e).ok())
        .unwrap_or_default();
    if exe.starts_with("/usr") {
        InstallKind::Package
    } else if exe.parent() == paths.user_bin().parent() {
        InstallKind::User
    } else {
        InstallKind::NotInstalled
    }
}

pub fn package_command(channel: Channel) -> String {
    match channel {
        Channel::Stable => "paru -S cachyplay".into(),
        Channel::Beta => "paru -S cachyplay-beta".into(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_missing_qt_library_is_recognised() {
        assert!(super::missing_libraries(
            "cachyplay-gui: error while loading shared libraries: libQt6Quick.so.6: cannot open shared object file"
        ));
        assert!(!super::missing_libraries(
            "[FAIL] the window's Main.qml is missing from this build"
        ));
    }

    fn rel(tag: &str, asset: bool) -> Release {
        Release {
            tag: tag.into(),
            prerelease: tag.contains('-'),
            notes: String::new(),
            page: String::new(),
            asset: asset.then(|| format!("cachyplay-{tag}-x86_64-linux.tar.zst")),
            asset_url: None,
            sums_url: None,
            sig_url: Some("https://x/SHA256SUMS.minisig".into()),
            fixes_url: None,
        }
    }

    #[test]
    fn unsigned_releases_are_not_available_yet() {
        let mut unsigned = rel("v0.1.0-beta.16", true);
        unsigned.sig_url = None;
        let r = vec![rel("v0.1.0-beta.15", true), unsigned];
        assert_eq!(pick(&r, Channel::Beta).unwrap().tag, "v0.1.0-beta.15");
    }

    #[test]
    fn both_signing_keys_are_built_in() {
        let keys = key_lines(embedded_keys());
        assert_eq!(keys.len(), 2, "primary and backup");
        for k in keys {
            minisign_verify::PublicKey::from_base64(k).expect("valid key");
        }
    }

    #[test]
    fn a_tampered_or_unsigned_update_is_refused() {
        if sys::which("zstd").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        let bin = p.user_bin();
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::write(&bin, "old-cli").unwrap();
        // Unsigned: refused.
        let (archive, sums) = fake_release(d.path(), "v0.2.0", false);
        let e = install_from_files(&p, &archive, &sums, "v0.2.0").unwrap_err();
        assert!(e.to_string().contains("isn't signed"), "{e}");
        // Signed by some other key: refused.
        let other = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/signing/SHA256SUMS.txt.minisig");
        fs::copy(other, sig_path(&sums)).unwrap();
        let e = install_from_files(&p, &archive, &sums, "v0.2.0").unwrap_err();
        assert!(e.to_string().contains("doesn't match"), "{e}");
        assert_eq!(
            fs::read_to_string(&bin).unwrap(),
            "old-cli",
            "nothing changed"
        );
    }

    #[test]
    fn settings_files_are_migrated_and_backed_up() {
        let (v, changed) = migrate(serde_json::json!({"channel": "beta"}));
        assert!(changed);
        assert_eq!(v["settings_version"], SETTINGS_VERSION);
        assert_eq!(v["channel"], "beta");
        assert_eq!(
            v["tour_seen"], true,
            "existing users aren't shown the tour by itself"
        );
        let s: Settings = serde_json::from_value(v.clone()).unwrap();
        assert!(s.daily_check, "the daily check is on unless turned off");
        assert!(s.ask_on_close, "the question is on unless turned off");
        assert!(!s.tray, "the tray is off unless turned on");
        let (_, again) = migrate(v);
        assert!(!again, "already current");
        // A newer file than this version knows is left as it is.
        let (v, changed) = migrate(serde_json::json!({"settings_version": 99}));
        assert!(!changed);
        assert_eq!(v["settings_version"], 99);

        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        fs::create_dir_all(&p.config).unwrap();
        fs::write(p.config.join("settings.json"), r#"{"channel":"stable"}"#).unwrap();
        let s = Settings::load(&p);
        assert_eq!(s.channel, Channel::Stable);
        let saved: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(p.config.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(
            saved["settings_version"], SETTINGS_VERSION,
            "migrated file saved"
        );
        let backups = fs::read_dir(p.config.join("backups")).unwrap().count();
        assert_eq!(backups, 1, "old file kept before the first save");
        s.save(&p).unwrap();
        assert_eq!(
            fs::read_dir(p.config.join("backups")).unwrap().count(),
            1,
            "at most every 15 minutes"
        );
    }

    #[test]
    fn whats_new_picks_this_versions_bullets() {
        let log = "# Changelog\n\n## [0.1.0] - Unreleased\n\nIntro\n\n### Added\n- **A (beta.17)**: one\n  more\n- **B (beta.16)**: old\n\n### Changed\n- **C (beta.17)**: two\n";
        let w = whats_new(log, "0.1.0-beta.17");
        assert_eq!(
            w,
            "### Added\n- **A**: one more\n\n### Changed\n- **C**: two"
        );
        assert!(whats_new(log, "0.1.0").contains("Intro"));
        assert!(whats_new(log, "0.1.0-beta.99").contains("CHANGELOG"));
    }

    #[test]
    fn recognises_dns_failures() {
        assert!(dns_failure(
            "curl: (6) Could not resolve host: api.github.com"
        ));
        assert!(!dns_failure(
            "curl: (22) The requested URL returned error: 404"
        ));
    }

    #[test]
    fn skips_releases_without_a_download() {
        // beta.9's build failed and it was published empty: never offer it.
        let r = vec![rel("v0.1.0-beta.8", true), rel("v0.1.0-beta.9", false)];
        assert_eq!(pick(&r, Channel::Beta).unwrap().tag, "v0.1.0-beta.8");
    }

    #[test]
    fn switch_to_stable_now() {
        let r = vec![rel("v0.1.0", true), rel("v0.1.1-beta.2", true)];
        // On the newer beta with Stable chosen: offer to go back to 0.1.0.
        assert_eq!(stable_now(&r, "0.1.1-beta.2").unwrap().tag, "v0.1.0");
        // On a beta of 0.1.0: 0.1.0 is simply newer, a normal update, not this.
        assert!(stable_now(&r, "0.1.0-beta.11").is_none());
        // On stable already: nothing.
        assert!(stable_now(&r, "0.1.0").is_none());
        // No stable release yet: nothing to switch to.
        assert!(stable_now(&[rel("v0.1.0-beta.10", true)], "0.1.0-beta.10").is_none());
    }

    #[test]
    fn checks_update_signatures_when_a_key_is_set() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/signing");
        let key = fs::read_to_string(dir.join("minisign.pub")).unwrap();
        let sums = fs::read_to_string(dir.join("SHA256SUMS.txt")).unwrap();
        let sig = dir.join("SHA256SUMS.txt.minisig");
        verify_signature(&key, &sums, &sig).unwrap();
        // A changed checksum file is refused.
        let e = verify_signature(&key, &sums.replace("abc123", "evil99"), &sig).unwrap_err();
        assert!(e.to_string().contains("doesn't match"), "{e}");
        // No signature with a key set: refused.
        assert!(verify_signature(&key, &sums, &dir.join("missing.minisig")).is_err());
        // Either of several keys is accepted.
        let both = format!("{}\n{key}", embedded_keys());
        verify_signature(&both, &sums, &sig).unwrap();
        // Only the built-in keys: this test signature isn't theirs.
        assert!(verify_signature(embedded_keys(), &sums, &sig).is_err());
    }

    use super::*;

    #[test]
    fn whats_new_reads_the_versions_own_section() {
        let log = "# Changelog\n\n## [0.1.0-beta.25]\n\nSummary.\n\n### Added\n- New thing,\n  wrapped.\n  - A detail.\n\n## [0.1.0-beta.24]\n\n### Changed\n- Old thing.\n";
        let w = whats_new(log, "0.1.0-beta.25");
        assert_eq!(
            w,
            "Summary.\n\n### Added\n- New thing, wrapped.\n- A detail."
        );
        assert!(whats_new(log, "0.1.0-beta.24").contains("Old thing."));
        // The real changelog has this version's section.
        assert!(!whats_new(include_str!("../../../../CHANGELOG.md"), crate::VERSION).is_empty());
    }

    /// The road to 1.0: betas, then release candidates, then the release. Release candidates are
    /// GitHub pre-releases, so only the Beta channel is offered them.
    #[test]
    fn release_candidates_sort_between_betas_and_the_release() {
        let v = |s: &str| Version::parse(s).unwrap();
        assert!(v("0.1.0-beta.24") < v("1.0.0-rc.1"));
        assert!(v("1.0.0-beta.30") < v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc.1") < v("1.0.0-rc.2"));
        assert!(v("1.0.0-rc.9") < v("1.0.0-rc.10"));
        assert!(v("1.0.0-rc.10") < v("1.0.0"));
        assert!(v("1.0.0") < v("1.0.1-beta.1"));
    }

    #[test]
    fn version_order() {
        let v = |s| Version::parse(s).unwrap();
        assert!(v("v0.1.0") > v("0.1.0-beta.2"));
        assert!(v("0.1.0-beta.10") > v("0.1.0-beta.2"));
        assert!(v("0.2.0-beta.1") > v("0.1.0"));
        assert!(v("1.0.0") > v("0.9.9"));
        assert_eq!(v("v0.1.0"), v("0.1.0"));
        assert!(Version::parse("1.2").is_none());
        assert!(v("0.1.0-beta.15") > v("0.1.0-beta.9"));
        assert!(v("0.1.0-rc.1") > v("0.1.0-beta.20"));
    }

    const API: &str = r#"[
      {"tag_name":"v0.2.0-beta.1","prerelease":true,"draft":false,"body":"beta notes","html_url":"https://x/b",
       "assets":[{"name":"cachyplay-v0.2.0-beta.1-x86_64-linux.tar.zst","browser_download_url":"https://x/b.tar.zst"},
                 {"name":"SHA256SUMS","browser_download_url":"https://x/bsums"},
                 {"name":"SHA256SUMS.minisig","browser_download_url":"https://x/bsums.minisig"},
                 {"name":"SHA256SUMS.txt","browser_download_url":"https://x/old"}]},
      {"tag_name":"v0.1.0","prerelease":false,"draft":false,"body":"stable notes","html_url":"https://x/s",
       "assets":[{"name":"cachyplay-v0.1.0-x86_64-linux.tar.zst","browser_download_url":"https://x/s.tar.zst"},
                 {"name":"SHA256SUMS.txt","browser_download_url":"https://x/ssums"},
                 {"name":"SHA256SUMS.txt.minisig","browser_download_url":"https://x/ssums.minisig"}]},
      {"tag_name":"v9.9.9","prerelease":false,"draft":true,"body":"","html_url":"","assets":[]}
    ]"#;

    #[test]
    fn picks_by_channel_and_ignores_drafts() {
        let rs = parse_releases(API).unwrap();
        assert_eq!(rs.len(), 2);
        assert_eq!(pick(&rs, Channel::Stable).unwrap().tag, "v0.1.0");
        let beta = pick(&rs, Channel::Beta).unwrap();
        assert_eq!(beta.tag, "v0.2.0-beta.1");
        assert_eq!(
            beta.asset.as_deref(),
            Some("cachyplay-v0.2.0-beta.1-x86_64-linux.tar.zst")
        );
        assert_eq!(
            beta.sums_url.as_deref(),
            Some("https://x/bsums"),
            "new name preferred"
        );
        assert_eq!(beta.sig_url.as_deref(), Some("https://x/bsums.minisig"));
        let stable = pick(&rs, Channel::Stable).unwrap();
        assert_eq!(
            stable.sig_url.as_deref(),
            Some("https://x/ssums.minisig"),
            "old name still read"
        );
    }

    #[test]
    fn settings_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        assert_eq!(Settings::load(&p).channel, default_channel());
        Settings {
            channel: Channel::Beta,
            ..Default::default()
        }
        .save(&p)
        .unwrap();
        assert_eq!(Settings::load(&p).channel, Channel::Beta);
    }

    /// Build a release archive whose `cachyplay` prints the given version.
    fn fake_release(dir: &Path, tag: &str, corrupt: bool) -> (PathBuf, PathBuf) {
        let name = format!("cachyplay-{tag}-x86_64-linux");
        let root = dir.join("build").join(&name);
        fs::create_dir_all(&root).unwrap();
        let ver = tag.trim_start_matches('v');
        for bin in ["cachyplay", GUI_BIN] {
            let p = root.join(bin);
            fs::write(&p, format!("#!/bin/sh\necho \"{bin} {ver}\"\n")).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let dl = dir.join("dl");
        fs::create_dir_all(&dl).unwrap();
        let archive = dl.join(format!("{name}.tar.zst"));
        let st = std::process::Command::new("tar")
            .args(["--zstd", "-cf"])
            .arg(&archive)
            .arg("-C")
            .arg(dir.join("build"))
            .arg(&name)
            .status()
            .unwrap();
        assert!(st.success());
        let out = std::process::Command::new("sha256sum")
            .arg(&archive)
            .output()
            .unwrap();
        let mut hash = String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .next()
            .unwrap()
            .to_string();
        if corrupt {
            hash = "0".repeat(64);
        }
        let sums = dl.join("SHA256SUMS.txt");
        fs::write(&sums, format!("{hash}  {name}.tar.zst\n")).unwrap();
        (archive, sums)
    }

    #[test]
    fn installs_verified_update_and_rolls_back() {
        if sys::which("zstd").is_none() {
            eprintln!("skipping: zstd not installed");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        let bin = p.user_bin();
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::write(&bin, "old-cli").unwrap();
        fs::write(bin.with_file_name(GUI_BIN), "old-gui").unwrap();

        let (archive, sums) = fake_release(d.path(), "v0.2.0-beta.1", false);
        let msg = install_from_files_with(&p, &archive, &sums, "v0.2.0-beta.1", "").unwrap();
        assert!(msg.contains("v0.2.0-beta.1"));
        assert!(fs::read_to_string(&bin).unwrap().contains("0.2.0-beta.1"));
        assert_eq!(fs::read_to_string(prev_path(&bin)).unwrap(), "old-cli");
        assert_eq!(prev_files(&p).len(), 2);

        roll_back(&p).unwrap();
        assert_eq!(fs::read_to_string(&bin).unwrap(), "old-cli");
        assert_eq!(
            fs::read_to_string(bin.with_file_name(GUI_BIN)).unwrap(),
            "old-gui"
        );
        assert!(prev_files(&p).is_empty());
    }

    #[test]
    fn refuses_bad_checksum_or_wrong_version() {
        if sys::which("zstd").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        let bin = p.user_bin();
        fs::create_dir_all(bin.parent().unwrap()).unwrap();
        fs::write(&bin, "old-cli").unwrap();

        let (archive, sums) = fake_release(d.path(), "v0.2.0", true);
        assert!(install_from_files_with(&p, &archive, &sums, "v0.2.0", "")
            .unwrap_err()
            .to_string()
            .contains("checksum"));
        let (archive, sums) = fake_release(&d.path().join("b"), "v0.2.0", false);
        assert!(
            install_from_files_with(&p, &archive, &sums, "v0.3.0", "").is_err(),
            "version mismatch is refused"
        );
        assert_eq!(
            fs::read_to_string(&bin).unwrap(),
            "old-cli",
            "nothing changed"
        );
    }
}
