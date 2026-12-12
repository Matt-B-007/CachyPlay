// SPDX-License-Identifier: GPL-3.0-or-later
//! Release notes and picking the release to offer from the list GitHub gives.

use super::*;

/// "What's new" for `version`, from the changelog: the bullets marked with this beta (for
/// example "(beta.17)") under their headings, or this version's whole section for a finished
/// release. Continuation lines of a bullet are kept with it.
pub fn whats_new(changelog: &str, version: &str) -> String {
    // The changelog has a section per version: "## [0.1.0-beta.25]".
    if let Some(section) = changelog
        .split("\n## [")
        .find(|s| s.starts_with(&format!("{version}]")))
    {
        // Wrapped lines join the line they continue; nested bullets become bullets.
        let mut out: Vec<String> = Vec::new();
        for line in section.lines().skip(1) {
            let t = line.trim();
            let continues = line.starts_with("  ") && !t.starts_with("- ");
            match out.last_mut() {
                Some(prev) if continues && !prev.is_empty() => {
                    prev.push(' ');
                    prev.push_str(t);
                }
                _ => out.push(t.to_string()),
            }
        }
        return out.join("\n").trim().to_string();
    }
    // Older changelogs: one section for 0.1.0, with each line tagged "(beta.N)".
    let base = version.split('-').next().unwrap_or(version);
    let section = changelog
        .split("\n## [")
        .find(|s| s.starts_with(&format!("{base}]")))
        .unwrap_or("");
    let tag = version.split_once('-').map(|(_, pre)| format!("({pre})"));
    let Some(tag) = tag else {
        return section
            .lines()
            .skip(1)
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string();
    };
    let mut out = String::new();
    let mut heading: Option<&str> = None;
    let mut keep = false;
    for line in section.lines() {
        if let Some(hd) = line.strip_prefix("### ") {
            heading = Some(hd);
            keep = false;
        } else if line.starts_with("- ") {
            keep = line.contains(&tag);
            if keep {
                if let Some(hd) = heading.take() {
                    out.push_str(&format!("\n### {hd}\n"));
                }
                out.push_str(line);
                out.push('\n');
            }
        } else if keep && line.starts_with("  ") {
            out.pop();
            out.push(' ');
            out.push_str(line.trim());
            out.push('\n');
        } else {
            keep = false;
        }
    }
    let out = out.trim().to_string();
    if out.is_empty() {
        format!("CachyPlay {version}. See CHANGELOG.md for the full list of changes.")
    } else {
        out.replace(&format!(" {tag}"), "")
    }
}

/// Parse the GitHub releases API response.
pub fn parse_releases(json: &str) -> Result<Vec<Release>> {
    let v: serde_json::Value =
        serde_json::from_str(json).context("GitHub sent an unexpected answer")?;
    let arr = v.as_array().context("GitHub sent an unexpected answer")?;
    let mut out = Vec::new();
    for r in arr {
        if r["draft"].as_bool().unwrap_or(false) {
            continue;
        }
        let Some(tag) = r["tag_name"].as_str() else {
            continue;
        };
        let assets = r["assets"].as_array().cloned().unwrap_or_default();
        let find = |pred: &dyn Fn(&str) -> bool| {
            assets
                .iter()
                .find(|a| a["name"].as_str().is_some_and(pred))
                .map(|a| {
                    (
                        a["name"].as_str().unwrap_or("").to_string(),
                        a["browser_download_url"].as_str().unwrap_or("").to_string(),
                    )
                })
        };
        let asset = find(&|n: &str| n.ends_with("-x86_64-linux.tar.zst"));
        // New name first; releases before beta.16 only have SHA256SUMS.txt.
        let sums =
            find(&|n: &str| n == "SHA256SUMS").or_else(|| find(&|n: &str| n == "SHA256SUMS.txt"));
        let sig = sums
            .as_ref()
            .and_then(|(name, _)| find(&|n: &str| n == format!("{name}.minisig")));
        out.push(Release {
            tag: tag.to_string(),
            prerelease: r["prerelease"].as_bool().unwrap_or(false),
            notes: r["body"].as_str().unwrap_or("").trim().to_string(),
            page: r["html_url"].as_str().unwrap_or("").to_string(),
            asset: asset.as_ref().map(|a| a.0.clone()),
            asset_url: asset.map(|a| a.1),
            sums_url: sums.map(|s| s.1),
            sig_url: sig.map(|s| s.1),
            fixes_url: find(&|n: &str| n == crate::fixpacks::ASSET).map(|f| f.1),
        });
    }
    Ok(out)
}

/// The newest release on a channel. Beta sees betas and stable releases; Stable only releases.
pub fn pick(releases: &[Release], channel: Channel) -> Option<Release> {
    releases
        .iter()
        .filter(|r| channel == Channel::Beta || !r.prerelease)
        // A release whose build failed has nothing to download; offering it would only fail.
        .filter(|r| r.asset.is_some())
        // Unsigned: not available yet (still being published) or from before signing began.
        .filter(|r| r.sig_url.is_some())
        .filter_map(|r| Version::parse(&r.tag).map(|v| (v, r)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r)| r.clone())
}

/// Running a beta newer than every stable release: the newest stable release, to go back to.
/// None when running a stable version or when a newer stable exists (that's a normal update).
pub fn stable_now(releases: &[Release], current: &str) -> Option<Release> {
    let cur = Version::parse(current)?;
    if cur.0.pre.is_empty() {
        return None;
    }
    let stable = pick(releases, Channel::Stable)?;
    (Version::parse(&stable.tag)? < cur).then_some(stable)
}
