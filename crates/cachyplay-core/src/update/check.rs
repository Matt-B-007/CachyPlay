// SPDX-License-Identifier: GPL-3.0-or-later
//! Checking GitHub for a newer release (curl, or the GitHub CLI while the repository is private), with a cache.

use super::*;

/// Run curl; if the system's DNS can't find GitHub, try once more through public DNS over HTTPS.
pub(super) fn curl(args: &[&str], timeout: Duration) -> Option<(bool, String, String)> {
    let first = sys::run("curl", args, timeout);
    let dns_failed = first
        .as_ref()
        .is_some_and(|(ok, _, err)| !ok && dns_failure(err));
    if !dns_failed {
        return first;
    }
    for doh in DOH_SERVERS {
        let mut with: Vec<&str> = vec!["--doh-url", doh];
        with.extend_from_slice(args);
        let r = sys::run("curl", &with, timeout);
        if r.as_ref().is_some_and(|(ok, _, _)| *ok) {
            return r;
        }
    }
    first
}

/// A small JSON answer from GitHub's API (other release checks, like GE-Proton's).
pub(crate) fn curl_text(url: &str) -> Option<String> {
    match curl(
        &[
            "-fsSL",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            url,
        ],
        NET_TIMEOUT,
    ) {
        Some((true, body, _)) => Some(body),
        _ => None,
    }
}

/// Public DNS-over-HTTPS servers, tried in order when the system's DNS fails.
pub(super) const DOH_SERVERS: [&str; 2] =
    ["https://1.1.1.1/dns-query", "https://9.9.9.9/dns-query"];

/// curl's message when a host name can't be looked up (exit code 6).
pub fn dns_failure(stderr: &str) -> bool {
    stderr.contains("Could not resolve host") || stderr.contains("(6)")
}

pub(super) fn gh_ready() -> bool {
    sys::run("gh", &["auth", "status"], NET_TIMEOUT).is_some_and(|(ok, _, _)| ok)
}

/// Releases, from a copy at most a day old unless `force` (the user pressed "Check for updates").
/// GitHub allows 60 requests an hour without signing in, so the background check stays polite.
pub(super) fn releases_cached(paths: &Paths, force: bool) -> Result<Vec<Release>> {
    let cache = paths.state.join("releases.json");
    if !force && std::env::var_os("CACHYPLAY_RELEASES_FILE").is_none() {
        let fresh = fs::metadata(&cache)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age < std::time::Duration::from_secs(20 * 3600));
        if fresh {
            if let Ok(r) = fs::read_to_string(&cache)
                .map_err(anyhow::Error::from)
                .and_then(|t| parse_releases(&t))
            {
                return Ok(r);
            }
        }
    }
    let raw = fetch_raw()?;
    let releases = parse_releases(&raw)?;
    if std::env::var_os("CACHYPLAY_RELEASES_FILE").is_none() {
        let _ = fs::create_dir_all(&paths.state);
        let _ = crate::fsutil::atomic_write(&cache, raw.as_bytes());
    }
    Ok(releases)
}

/// GitHub's answer, as text.
pub(super) fn fetch_raw() -> Result<String> {
    // Tests and development: read a saved API response instead of asking GitHub.
    if let Some(p) = std::env::var_os("CACHYPLAY_RELEASES_FILE") {
        return Ok(fs::read_to_string(p)?);
    }
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=30");
    if let Some((true, body, _)) = curl(
        &[
            "-fsSL",
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            "CachyPlay-updater",
            &url,
        ],
        NET_TIMEOUT,
    ) {
        return Ok(body);
    }
    // Private repository (or GitHub unreachable via curl): try the signed-in GitHub CLI.
    if let Some((true, body, _)) = sys::run(
        "gh",
        &["api", &format!("repos/{REPO}/releases?per_page=30")],
        NET_TIMEOUT,
    ) {
        return Ok(body);
    }
    if sys::which("curl").is_none() {
        bail!("curl is not installed, so CachyPlay can't check for updates.");
    }
    bail!("Couldn't reach GitHub. Check your internet connection. (While the repository is private, updates need the GitHub CLI `gh` signed in.)")
}

pub fn check(paths: &Paths) -> UpdateStatus {
    check_with(paths, true)
}

/// The startup check: uses a copy of GitHub's answer up to a day old.
pub fn check_background(paths: &Paths) -> UpdateStatus {
    check_with(paths, false)
}

pub(super) fn check_with(paths: &Paths, force: bool) -> UpdateStatus {
    let settings = Settings::load(paths);
    let kind = install_kind(paths);
    let mut status = UpdateStatus {
        current: crate::VERSION.into(),
        channel: settings.channel,
        kind,
        latest: None,
        available: false,
        command: (kind == InstallKind::Package).then(|| package_command(settings.channel)),
        can_roll_back: paths.user_bin().with_extension("prev").is_file(),
        error: None,
        newer_beta: None,
        no_releases: false,
        stable_now: None,
        skipped: false,
        last_checked: None,
    };
    match releases_cached(paths, force) {
        Ok(releases) => {
            // A newer signed fix pack: installed quietly; Settings › Updates shows which is used.
            if std::env::var_os("CACHYPLAY_NO_FIX_PACKS").is_none() {
                if let Err(e) = crate::fixpacks::update(paths, &releases, settings.channel) {
                    crate::wrapper::log(paths, &format!("fix pack: {e:#}"));
                }
            }
            let latest = pick(&releases, settings.channel);
            let cur = Version::parse(crate::VERSION);
            let newer = |r: &Option<Release>| match (r, &cur) {
                (Some(r), Some(c)) => Version::parse(&r.tag).is_some_and(|v| v > *c),
                _ => false,
            };
            status.available = newer(&latest);
            if status.available
                && latest.as_ref().map(|r| r.tag.trim_start_matches('v'))
                    == settings
                        .skipped_version
                        .as_deref()
                        .map(|t| t.trim_start_matches('v'))
            {
                status.available = false;
                status.skipped = true;
            }
            if !status.available && settings.channel == Channel::Stable {
                let beta = pick(&releases, Channel::Beta);
                if newer(&beta) {
                    status.newer_beta = beta;
                }
            }
            if !status.available && settings.channel == Channel::Stable {
                status.stable_now = stable_now(&releases, crate::VERSION);
            }
            status.no_releases = releases.is_empty();
            status.latest = latest;
        }
        Err(e) => status.error = Some(format!("{e:#}")),
    }
    status.last_checked = fs::metadata(paths.state.join("releases.json"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(crate::clock::system_rfc3339_secs);
    status
}
