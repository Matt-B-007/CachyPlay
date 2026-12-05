// SPDX-License-Identifier: GPL-3.0-or-later
//! Driver advice: what the graphics driver history says about when a game's crashes started.

use super::*;

/// Whether a pacman package is part of the graphics driver: NVIDIA's driver and its kernel
/// modules, Mesa and its Vulkan drivers. Not tools like nvidia-settings or OpenCL.
pub fn is_driver_package(p: &str) -> bool {
    let p = p.strip_prefix("lib32-").unwrap_or(p);
    if p.starts_with("linux") {
        return p.contains("nvidia");
    }
    matches!(
        p,
        "nvidia"
            | "nvidia-open"
            | "nvidia-dkms"
            | "nvidia-open-dkms"
            | "nvidia-utils"
            | "nvidia-lts"
            | "mesa"
            | "vulkan-radeon"
            | "vulkan-intel"
            | "vulkan-nouveau"
    ) || (p.starts_with("nvidia-") && p.ends_with("-utils"))
}

/// What the driver history says about when this game's crashes started.
#[derive(Debug, Clone)]
pub struct DriverContext<'a> {
    /// This game's first GPU driver crash.
    pub first_crash: DateTime,
    /// The closest driver-related update before it (a kernel module rebuild counts).
    pub closest: Option<&'a DriverUpdate>,
    /// The newest real driver version change before it (not a rebuild of the same version).
    pub version_change: Option<&'a DriverUpdate>,
    /// Starts of this game after `version_change` and before the first crash that didn't crash,
    /// with how long each ran (seconds).
    pub ran_after: Vec<i64>,
    /// The longest this game lasted before a crash (seconds): runs shorter than this prove little.
    pub crashes_within: i64,
    /// Driver updates that only came after the first crash (they can't have caused it).
    pub after: Vec<&'a DriverUpdate>,
}

/// A newer driver version installed after the crashes began, with the game crashing on it too:
/// "The driver updated again on Dec 2 (… → 620.85.02), and it still crashes, so the newer driver
/// didn't fix it."
pub fn still_crashing_note(ev: &Evidence, c: &DriverContext) -> Option<String> {
    let newer = c
        .after
        .iter()
        .filter(|u| !u.package.starts_with("linux") && base(&u.from) != base(&u.to))
        .max_by_key(|u| u.at)?;
    let crashed_since = ev
        .events
        .iter()
        .any(|e| e.app_id.as_deref() == Some(ev.app_id.as_str()) && e.at > newer.at);
    crashed_since.then(|| {
        format!(
            "The driver updated again on {} ({} {} → {}), and it still crashes, so the newer driver didn't fix it.",
            newer.at.strftime("%b %-d"),
            newer.package,
            base(&newer.from),
            base(&newer.to)
        )
    })
}

/// "620.85.02" from "620.85.02-1": a rebuild of the same version isn't a driver change.
fn base(v: &str) -> String {
    v.rsplit_once('-')
        .map(|(a, _)| a.to_string())
        .unwrap_or_else(|| v.to_string())
}

/// The crashes going on now, when the game ran properly before them.
#[derive(Debug, Clone)]
pub struct Streak {
    /// The last start that ran properly before the crashes began.
    pub last_good: DateTime,
    /// How long that start ran (seconds).
    pub last_good_secs: i64,
    /// The Proton it ran on then (folder name from Steam's log).
    pub last_good_tool: Option<String>,
    /// The first start of the crashes going on now.
    pub first_bad: DateTime,
    /// A real graphics driver version change between the two: the likely cause.
    pub driver_change: Option<DriverUpdate>,
}

/// It ran properly (5 minutes or more without a crash), then every start since crashed or closed
/// within minutes. Starts after the newest crash don't matter here: they can be a fix being tested.
pub fn streak(ev: &Evidence) -> Option<Streak> {
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let runs = ev.runs(&all);
    let newest = runs
        .iter()
        .rposition(|r| r.outcome == history::Outcome::Crashed)?;
    let mut i = newest;
    while i > 0 && runs[i - 1].outcome.bad() {
        i -= 1;
    }
    let good = runs[..i].last()?;
    let secs = good.session.duration()?.as_secs();
    if !matches!(
        good.outcome,
        history::Outcome::Played | history::Outcome::Ok
    ) || secs < 5 * 60
    {
        return None;
    }
    let first_bad = runs[i].session.start;
    let driver_change = ev
        .driver_updates
        .iter()
        .filter(|u| {
            is_driver_package(&u.package)
                && !u.package.starts_with("linux")
                && base(&u.from) != base(&u.to)
                && u.at > good.session.start
                && u.at <= first_bad
        })
        .max_by_key(|u| u.at)
        .cloned();
    Some(Streak {
        last_good: good.session.start,
        last_good_secs: secs,
        last_good_tool: good.session.tool.clone(),
        first_bad,
        driver_change,
    })
}

pub fn driver_context(ev: &Evidence) -> Option<DriverContext<'_>> {
    let game_crashes = || {
        ev.events
            .iter()
            .filter(|e| e.app_id.as_deref() == Some(ev.app_id.as_str()))
            .map(|e| e.at)
    };
    // When it worked and then started crashing again, what matters is what changed before the
    // crashes going on now, not before the first crash it ever had.
    let first_crash = match streak(ev) {
        Some(s) => game_crashes().filter(|t| *t >= s.first_bad).min(),
        None => None,
    }
    .or_else(|| game_crashes().min())?;
    let drivers: Vec<&DriverUpdate> = ev
        .driver_updates
        .iter()
        .filter(|u| is_driver_package(&u.package))
        .collect();
    let closest = drivers
        .iter()
        .filter(|u| u.at <= first_crash)
        .max_by_key(|u| u.at)
        .copied();
    let version_change = drivers
        .iter()
        .filter(|u| {
            u.at <= first_crash && !u.package.starts_with("linux") && base(&u.from) != base(&u.to)
        })
        .max_by_key(|u| u.at)
        .copied();
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let runs = ev.runs(&all);
    let crashes_within = runs
        .iter()
        .filter(|r| r.outcome == history::Outcome::Crashed)
        .filter_map(|r| r.session.duration())
        .map(|d| d.as_secs())
        .max()
        .unwrap_or(0);
    let ran_after = version_change
        .map(|u| {
            runs.iter()
                .filter(|r| r.session.start > u.at && r.session.start < first_crash)
                .filter(|r| r.outcome != history::Outcome::Crashed)
                .filter_map(|r| r.session.duration())
                .map(|d| d.as_secs())
                .collect()
        })
        .unwrap_or_default();
    let after = drivers
        .iter()
        .filter(|u| u.at > first_crash)
        .copied()
        .collect();
    Some(DriverContext {
        first_crash,
        closest,
        version_change,
        ran_after,
        crashes_within,
        after,
    })
}

/// "4 times (4–5 min each)", and whether that's long enough to count.
pub fn ran_after_note(c: &DriverContext) -> Option<String> {
    if c.ran_after.is_empty() {
        return None;
    }
    let n = c.ran_after.len();
    let lo = c.ran_after.iter().min().copied().unwrap_or(0) / 60;
    let hi = c.ran_after.iter().max().copied().unwrap_or(0) / 60;
    let span = if lo == hi {
        format!("{lo} min")
    } else {
        format!("{lo}–{hi} min")
    };
    let long_enough = c
        .ran_after
        .iter()
        .any(|d| *d > c.crashes_within && c.crashes_within > 0);
    Some(format!(
        "It ran {n} time{} after that update without crashing ({span}{}){}",
        if n == 1 { "" } else { "s" },
        if n == 1 { "" } else { " each" },
        if long_enough {
            ", longer than it lasts when it crashes, so that update alone probably isn't the cause."
        } else {
            format!(
                ", but it crashes after up to {} min, so those runs were too short to clear it.",
                c.crashes_within / 60
            )
            .leak()
        }
    ))
}
