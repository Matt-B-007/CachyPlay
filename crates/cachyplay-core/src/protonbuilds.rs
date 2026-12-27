// SPDX-License-Identifier: GPL-3.0-or-later
//! Which exact build each Proton was, and when: Steam's log only names the folder, and CachyOS's
//! proton-cachyos, GE's "latest" and Valve's Protons change inside a folder that keeps its name.
//! With this a start says "proton-cachyos-slr 11.0-20261015", and History shows a Proton update
//! just before the crashes began, for starts without CachyPlay too.

use crate::clock::DateTime;
use crate::compat::Tool;
use crate::manage::{read_json, write_json};
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Build {
    /// "proton-cachyos-11.0-20261015-slr"
    pub build: String,
    /// When it was installed (the PC's wall-clock time, "2026-11-20T18:02:11").
    pub since: String,
}

/// Folder name → its builds, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Builds {
    #[serde(default)]
    pub tools: BTreeMap<String, Vec<Build>>,
}

const KEPT: usize = 12;
const FORMAT: &str = "%Y-%m-%dT%H:%M:%S";

fn file(paths: &Paths) -> PathBuf {
    paths.state.join("proton-builds.json")
}

/// The build a Proton's own `version` file names ("1733265492 proton-9.0-4" → "proton-9.0-4").
pub fn build_of(tool_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(tool_dir.join("version")).ok()?;
    text.split_whitespace()
        .last()
        .filter(|b| b.chars().any(|c| c.is_ascii_digit()))
        .map(str::to_string)
}

/// When the file arrived on this PC. (Its "modified" time is when the package was made.)
fn installed_at(tool_dir: &Path) -> Option<DateTime> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(tool_dir.join("version")).ok()?;
    let secs = u64::try_from(m.ctime()).ok()?;
    crate::clock::from_system(std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs))
}

impl Builds {
    /// The saved record with what's installed now added. Writes nothing.
    pub fn read(paths: &Paths, tools: &[Tool]) -> Builds {
        let mut b: Builds = read_json(&file(paths)).unwrap_or_default();
        for t in tools {
            if let (Some(build), Some(at)) = (build_of(&t.path), installed_at(&t.path)) {
                b.add(&t.folder, &build, at);
            }
        }
        b
    }

    fn add(&mut self, folder: &str, build: &str, at: DateTime) {
        let list = self.tools.entry(folder.to_string()).or_default();
        if list.last().is_some_and(|l| l.build == build) {
            return;
        }
        list.push(Build {
            build: build.to_string(),
            since: at.strftime(FORMAT).to_string(),
        });
        let extra = list.len().saturating_sub(KEPT);
        list.drain(..extra);
    }

    /// The build of `folder` at `at`: None before the first one known.
    pub fn at(&self, folder: &str, at: DateTime) -> Option<&str> {
        self.of(folder)?
            .iter()
            .rev()
            .find(|b| crate::clock::parse(&b.since, FORMAT).is_some_and(|s| s <= at))
            .map(|b| b.build.as_str())
    }

    fn of(&self, folder: &str) -> Option<&Vec<Build>> {
        self.tools
            .iter()
            .find(|(f, _)| crate::advice::same_tool(f, folder))
            .map(|(_, l)| l)
    }

    /// Updates seen for `folder`: (when, from, to).
    pub fn updates(&self, folder: &str) -> Vec<(DateTime, String, String)> {
        self.of(folder)
            .map(|l| {
                l.windows(2)
                    .filter_map(|w| {
                        let at = crate::clock::parse(&w[1].since, FORMAT)?;
                        Some((at, w[0].build.clone(), w[1].build.clone()))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// A tool with its exact build when the folder's name doesn't say it:
    /// "proton-cachyos-slr (11.0-20261015)", "Proton 10.0-4", "GE-Proton11-12".
    pub fn exact(&self, folder: &str, at: DateTime) -> String {
        let shown = crate::compat::friendly(folder);
        let Some(build) = self.at(folder, at) else {
            return shown;
        };
        with_build(&shown, build)
    }
}

/// "Proton 10.0" + "proton-10.0-4" → "Proton 10.0-4"; "proton-cachyos-slr" +
/// "proton-cachyos-11.0-20261015-slr" → "proton-cachyos-slr (11.0-20261015)".
pub fn with_build(shown: &str, build: &str) -> String {
    // From the first digit on, without "-slr" and "-x86_64" endings.
    let number = build
        .find(|c: char| c.is_ascii_digit())
        .map(|i| &build[i..])
        .unwrap_or(build)
        .trim_end_matches("-x86_64")
        .trim_end_matches("-x86_64_v3")
        .trim_end_matches("-slr");
    if shown.contains(number) {
        shown.to_string()
    } else if shown
        .strip_prefix("Proton ")
        .is_some_and(|v| number.starts_with(v))
    {
        format!("Proton {number}")
    } else {
        format!("{shown} ({number})")
    }
}

/// Write down what's installed now, if anything is new. Called when Protons change and after a
/// game was played, never while reading a page.
pub fn record(paths: &Paths, tools: &[Tool]) {
    let before: Builds = read_json(&file(paths)).unwrap_or_default();
    let now = Builds::read(paths, tools);
    if now != before {
        let _ = std::fs::create_dir_all(&paths.state);
        let _ = write_json(&file(paths), &now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_start_gets_the_build_it_ran_on() {
        let at = |d, h| crate::clock::at(2026, 11, d, h, 0, 0);
        let mut b = Builds::default();
        b.add(
            "proton-cachyos-slr",
            "proton-cachyos-11.0-20260925-slr",
            at(1, 0),
        );
        b.add(
            "proton-cachyos-slr",
            "proton-cachyos-11.0-20260925-slr",
            at(2, 0),
        );
        b.add(
            "proton-cachyos-slr",
            "proton-cachyos-11.0-20261015-slr",
            at(20, 0),
        );
        b.add("Proton 10.0", "proton-10.0-4", at(1, 0));
        assert_eq!(
            b.exact("proton-cachyos-slr", at(10, 0)),
            "proton-cachyos-slr (11.0-20260925)"
        );
        assert_eq!(
            b.exact("proton-cachyos-slr", at(21, 0)),
            "proton-cachyos-slr (11.0-20261015)"
        );
        // Before anything is known it doesn't guess.
        assert_eq!(
            b.exact("proton-cachyos-slr", at(1, 0) - crate::clock::hours(2)),
            "proton-cachyos-slr"
        );
        assert_eq!(b.updates("proton-cachyos-slr").len(), 1);
        // Steam's name and the folder's are the same Proton.
        assert_eq!(b.exact("proton_10", at(3, 0)), "Proton 10.0-4");
        assert_eq!(b.exact("GE-Proton11-12-x86_64", at(3, 0)), "GE-Proton11-12");
    }
}
