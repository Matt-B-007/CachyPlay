// SPDX-License-Identifier: GPL-3.0-or-later
//! The report's Proton history for one game (set to now, last ran, how each exact build did, which
//! generations were never tried), what other players found, and what CachyPlay couldn't check.

use super::*;
use crate::advice::Evidence;
use crate::history::Outcome;

/// Proton generations worth naming as not tried.
const GENERATIONS: [u64; 3] = [11, 10, 9];

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// "## Protons: set, ran on and tried".
pub(super) fn protons_section(ctx: &Ctx, ev: &Evidence) -> String {
    if ev.native_linux.is_some() {
        return String::new();
    }
    let mut s = String::from("\n## Protons: set, ran on and tried\n\n");
    s.push_str(&format!(
        "- Set to now: {}\n- Last start ran on: {}\n",
        crate::advice::set_to(ctx, ev),
        crate::advice::last_ran(ev).unwrap_or_else(|| "not in Steam's log".into())
    ));
    if let Some(b) = crate::advice::works_by_itself(ev) {
        s.push_str(&format!(
            "- By itself: {} ({}, {} in all, nothing in the launch options and no fixes)\n",
            b.line(),
            plural(b.starts, "clean start"),
            crate::progress::mins_text(b.minutes * 60),
        ));
    }
    let crashes: Vec<&crashmatch::CrashEvent> = ev.events.iter().collect();
    // Exact build → [starts, driver crashes, said it froze or crashed, ran 3 minutes or more
    // without either].
    let mut per: Vec<(String, [usize; 4])> = Vec::new();
    let mut tried: Vec<u64> = Vec::new();
    let mut unknown_generation = false;
    for r in ev.runs(&crashes) {
        let Some(tool) = r.session.tool.as_deref() else {
            continue;
        };
        let shown = ev.builds.exact(tool, r.session.start);
        let g = crate::compat::generation_of(tool)
            .or_else(|| crate::compat::generation_of(ev.builds.at(tool, r.session.start)?))
            .or_else(|| {
                let t = ev
                    .tools
                    .iter()
                    .find(|t| crate::advice::same_tool(&t.folder, tool))?;
                crate::compat::generation(t)
            });
        match g {
            Some(g) if !tried.contains(&g) => tried.push(g),
            None => unknown_generation = true,
            _ => {}
        }
        let i = per
            .iter()
            .position(|(n, _)| *n == shown)
            .unwrap_or_else(|| {
                per.push((shown.clone(), [0; 4]));
                per.len() - 1
            });
        let c = &mut per[i].1;
        c[0] += 1;
        match r.outcome {
            Outcome::Crashed if r.said => c[2] += 1,
            Outcome::Crashed => c[1] += 1,
            Outcome::Played | Outcome::Ok => c[3] += 1,
            _ => {}
        }
    }
    for (name, [starts, driver, said, ok]) in &per {
        let mut bits = Vec::new();
        if *driver > 0 {
            bits.push(plural(*driver, "graphics driver crash").replace("crashs", "crashes"));
        }
        if *said > 0 {
            bits.push(format!("{said} you said froze or crashed"));
        }
        if *ok > 0 {
            bits.push(format!("{ok} with no crash seen"));
        }
        let rest = starts - driver - said - ok;
        if rest > 0 {
            bits.push(format!("{rest} too short to tell"));
        }
        s.push_str(&format!(
            "- {name}: {} ({})\n",
            plural(*starts, "start"),
            bits.join(", ")
        ));
    }
    if per.is_empty() {
        s.push_str("- No start on a Proton in Steam's log.\n");
        return s;
    }
    tried.sort_unstable_by(|a, b| b.cmp(a));
    let names = |v: &[u64]| {
        v.iter()
            .map(|g| format!("Proton {g}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let have = |g: u64| {
        ev.tools
            .iter()
            .any(|t| crate::compat::generation(t) == Some(g))
    };
    let not: Vec<String> = GENERATIONS
        .into_iter()
        .filter(|g| !tried.contains(g))
        .map(|g| {
            format!(
                "Proton {g} ({})",
                if have(g) {
                    "installed"
                } else {
                    "not installed"
                }
            )
        })
        .collect();
    s.push_str(&format!(
        "- Tried: {}{}{}. Not tried: {}.\n",
        if tried.is_empty() {
            "unknown".into()
        } else {
            names(&tried)
        },
        if tried.len() == 1 { " only" } else { "" },
        if unknown_generation {
            " (some starts: generation unknown)"
        } else {
            ""
        },
        if not.is_empty() {
            "none of the usual ones".into()
        } else {
            not.join(", ")
        }
    ));
    s
}

/// "## What other players found".
pub(super) fn players_section(ev: &Evidence) -> String {
    let all = crate::advice::players_found(ev);
    let mut s = String::from("\n## What other players found\n\n");
    if all.is_empty() {
        s.push_str(&format!(
            "Nothing in CachyPlay's list for this game (counted from ProtonDB reports up to {}).\n",
            crate::knownfixes::day(crate::knownfixes::read_up_to())
        ));
        return s;
    }
    s.push_str(&format!(
        "Counted from ProtonDB reports up to {}; this PC's own results count for more.\n\n",
        crate::knownfixes::day(crate::knownfixes::read_up_to())
    ));
    for k in &all {
        s.push_str(&format!(
            "- {}: {}.{}{}\n",
            k.title.trim_end_matches('.'),
            k.counted,
            if k.state.is_empty() {
                String::new()
            } else {
                format!(" Here: {}.", k.state)
            },
            if k.text.is_empty() {
                String::new()
            } else {
                format!(" {}", k.text)
            }
        ));
    }
    s
}

/// "## What CachyPlay couldn't check": gaps in this report, so nobody reads silence as "fine".
pub(super) fn unchecked_section(i: &Inputs, ev: Option<&Evidence>) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(ev) = ev {
        let crashes: Vec<&crashmatch::CrashEvent> = ev.events.iter().collect();
        let runs = ev.runs(&crashes);
        let last: Vec<_> = runs.iter().rev().take(10).collect();
        let off = last
            .iter()
            .filter(|r| {
                !ev.launches.iter().any(|l| {
                    crate::clock::wall(&l.started_at).is_some_and(|t| {
                        crate::clock::between(r.session.start, t).as_secs().abs() < 60
                    })
                })
            })
            .count();
        if off > 0 {
            out.push(format!(
                "CachyPlay was off for {off} of the last {}: for those, no exit code, kernel or settings the game received.",
                plural(last.len(), "start")
            ));
        }
        let silent = last
            .iter()
            .filter(|r| {
                matches!(r.outcome, Outcome::Played | Outcome::Ok)
                    && ev
                        .notes
                        .get(r.session.start)
                        .is_none_or(|n| n.kind.is_empty())
            })
            .count();
        if silent > 0 && (!ev.game_events_seen().is_empty() || ev.froze()) {
            out.push(format!(
                "How {} ended: no driver error, and nobody said. A frozen picture can leave nothing in any log.",
                if silent == 1 { "1 start".into() } else { format!("{silent} starts") }
            ));
        }
        let no_build = last
            .iter()
            .filter(|r| {
                r.session.tool.as_deref().is_some_and(|t| {
                    ev.builds.at(t, r.session.start).is_none()
                        && crate::compat::version_key(t).len() < 2
                })
            })
            .count();
        if no_build > 0 {
            out.push(format!(
                "Which exact Proton build {} ran on: from before CachyPlay kept a record of builds.",
                plural(no_build, "start")
            ));
        }
        if i.proton_log.is_none() || i.proton_note.is_some() {
            out.push("What Proton and the Direct3D layers logged: there's no Proton log of the latest start.".into());
        }
    }
    if i.journal_now.is_none() {
        out.push(
            "The kernel's log since the PC started: not readable, so graphics driver crashes may be missing."
                .into(),
        );
    }
    if i.journal_prev.is_none() {
        out.push(
            "The kernel's log from before the last restart: not there or not readable.".into(),
        );
    }
    out.push("Heat, power and clocks at the moment of a crash, unless a recording is attached; whether the graphics card or its memory is faulty; the game's own servers.".into());
    let mut s = String::from("\n## What CachyPlay couldn't check\n\n");
    for l in out {
        s.push_str(&format!("- {l}\n"));
    }
    s
}
