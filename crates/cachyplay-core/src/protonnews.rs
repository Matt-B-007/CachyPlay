// SPDX-License-Identifier: GPL-3.0-or-later
//! New GE-Proton releases. proton-cachyos updates with the system and Proton Experimental with
//! Steam, but GE-Proton only changes when someone opens ProtonUp-Qt. So when GE-Proton is
//! installed and the daily update check is on, CachyPlay looks at GE-Proton's GitHub releases at
//! most once a day and says when a newer build is out. It never installs or switches anything.

use crate::compat::{family, version_key, Tool};
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

/// Where GE-Proton is published.
pub const GE_REPO: &str = "GloriousEggroll/proton-ge-custom";

/// The newest GE-Proton release, as last seen on GitHub.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GeRelease {
    /// "GE-Proton11-13"
    pub tag: String,
    /// The release page.
    pub url: String,
}

/// "GE-Proton11-13 is out (you have GE-Proton11-12)".
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GeNews {
    pub latest: String,
    /// The newest GE-Proton installed here.
    pub installed: String,
    pub url: String,
}

fn cache(paths: &Paths) -> PathBuf {
    paths.state.join("ge-proton-release.json")
}

/// The release seen last time, without asking GitHub.
pub fn cached(paths: &Paths) -> Option<GeRelease> {
    if let Some(p) = std::env::var_os("CACHYPLAY_GE_RELEASE_FILE") {
        return parse(&fs::read_to_string(p).ok()?);
    }
    crate::manage::read_json(&cache(paths))
}

/// GitHub's "latest release" answer: `tag_name` and `html_url`.
fn parse(text: &str) -> Option<GeRelease> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    Some(GeRelease {
        tag: v.get("tag_name")?.as_str()?.to_string(),
        url: v
            .get("html_url")
            .and_then(|u| u.as_str())
            .unwrap_or("https://github.com/GloriousEggroll/proton-ge-custom/releases")
            .to_string(),
    })
}

/// The newest GE-Proton installed here (by version, not folder order).
pub fn newest_installed(tools: &[Tool]) -> Option<&Tool> {
    tools
        .iter()
        .filter(|t| family(&t.name) == "ge-proton")
        .max_by(|a, b| version_key(&a.name).cmp(&version_key(&b.name)))
}

/// Look again if the copy is more than a day old (or `force`), but only when GE-Proton is
/// installed and the daily update check is on. Returns what's known afterwards.
pub fn refresh(paths: &Paths, tools: &[Tool], force: bool) -> Option<GeRelease> {
    if std::env::var_os("CACHYPLAY_GE_RELEASE_FILE").is_some() {
        return cached(paths);
    }
    let settings = crate::update::Settings::load(paths);
    if newest_installed(tools).is_none() || (!settings.daily_check && !force) {
        return cached(paths);
    }
    let fresh = fs::metadata(cache(paths))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < Duration::from_secs(20 * 3600));
    if fresh && !force {
        return cached(paths);
    }
    let url = format!("https://api.github.com/repos/{GE_REPO}/releases/latest");
    let got = crate::update::curl_text(&url).and_then(|t| parse(&t));
    if let Some(r) = &got {
        let _ = fs::create_dir_all(&paths.state);
        let _ = crate::manage::write_json(&cache(paths), r);
    }
    got.or_else(|| cached(paths))
}

fn dismissed_file(paths: &Paths) -> PathBuf {
    paths.state.join("ge-proton-dismissed")
}

/// "Hide until the next one": this release isn't mentioned again, the next one is.
pub fn dismiss(paths: &Paths, tag: &str) -> anyhow::Result<()> {
    fs::create_dir_all(&paths.state)?;
    crate::fsutil::atomic_write(&dismissed_file(paths), tag.as_bytes())?;
    Ok(())
}

/// The notice for the window: news, unless this release was hidden.
pub fn notice(paths: &Paths, tools: &[Tool]) -> Option<GeNews> {
    let n = news(cached(paths).as_ref(), tools)?;
    let hidden = fs::read_to_string(dismissed_file(paths)).unwrap_or_default();
    (hidden.trim() != n.latest).then_some(n)
}

/// A newer GE-Proton than any installed, if there is one.
pub fn news(release: Option<&GeRelease>, tools: &[Tool]) -> Option<GeNews> {
    let r = release?;
    let have = newest_installed(tools)?;
    (version_key(&r.tag) > version_key(&have.name)).then(|| GeNews {
        latest: r.tag.clone(),
        installed: crate::compat::friendly(&have.name),
        url: r.url.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ge(name: &str) -> Tool {
        Tool {
            name: name.into(),
            folder: name.into(),
            display: name.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_newer_ge_proton_is_news_and_an_older_one_isnt() {
        let release = parse(r#"{"tag_name":"GE-Proton11-13","html_url":"https://example/r"}"#);
        let tools = vec![
            ge("GE-Proton10-25"),
            ge("GE-Proton11-12"),
            ge("proton-cachyos-slr"),
        ];
        assert_eq!(newest_installed(&tools).unwrap().name, "GE-Proton11-12");
        assert_eq!(
            news(release.as_ref(), &tools),
            Some(GeNews {
                latest: "GE-Proton11-13".into(),
                installed: "GE-Proton11-12".into(),
                url: "https://example/r".into(),
            })
        );
        let same = parse(r#"{"tag_name":"GE-Proton11-12"}"#);
        assert_eq!(news(same.as_ref(), &tools), None);
        // No GE-Proton installed: nothing to say.
        assert_eq!(news(release.as_ref(), &[ge("proton-cachyos-slr")]), None);
    }
}
