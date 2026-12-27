// SPDX-License-Identifier: GPL-3.0-or-later
//! Which change made the difference: what the starts that ran fine have in common.

use super::*;

/// Say what made the difference when the starts show it: often not the newest change.
pub(super) fn apply_credit(p: &mut Progress, credit: Option<&Credit>) {
    if matches!(p.stage, Stage::SeemsToWork | Stage::WorksWithFix)
        && p.steam_fix.is_none()
        && p.steam_tool.is_none()
    {
        if let Some(c) = credit {
            // Nothing shared, but the changes made together are already named ("Direct3D 12 or
            // GE-Proton11-12"): that says more than "several changes".
            let named_together = p
                .fix_label
                .as_deref()
                .is_some_and(|l| l.contains(" or ") || l.contains(", "));
            if c.names.is_empty() && named_together {
                return;
            }
            let label = match c.names.as_slice() {
                [] => Some(SEVERAL.to_string()),
                [one] => Some(one.clone()),
                [a, b] => Some(format!("{a} or {b}")),
                [a, b, c] => Some(format!("{a}, {b} or {c}")),
                _ => None,
            };
            if let Some(label) = label {
                let kind = p
                    .headline
                    .split(':')
                    .next()
                    .unwrap_or("Works with a fix")
                    .to_string();
                p.headline = format!("{kind}: {label}");
                p.fix_label = Some(label);
                if c.names.is_empty() {
                    p.detail = Some(
                        format!(
                            "{} The starts that ran fine since the last crash didn't all have the same changes, so CachyPlay can't tell which one helped.",
                            p.detail.clone().unwrap_or_default()
                        )
                        .trim()
                        .to_string(),
                    );
                } else if c.names.len() > 1 {
                    p.detail = Some(
                        format!(
                            "{} {}, so CachyPlay can't tell which one helped.",
                            p.detail.clone().unwrap_or_default(),
                            if c.clean_runs_only {
                                "Every clean run had these"
                            } else {
                                "Every start since the last crash had these"
                            }
                        )
                        .trim()
                        .to_string(),
                    );
                }
                if c.names.len() == 1 && c.clean_runs_only {
                    p.detail = Some(
                        format!(
                            "{} Every clean run had it.",
                            p.detail.clone().unwrap_or_default()
                        )
                        .trim()
                        .to_string(),
                    );
                }
                if !c.names.is_empty() && c.typed.len() == c.names.len() {
                    p.steam_fix = Some(c.typed.join(" "));
                }
            }
        }
    }
}

/// The fix's name when the starts that ran fine share no single change.
pub(super) const SEVERAL: &str = "several changes went in together";

/// What made the difference: things every start that got past the old crash point had, and no
/// crashing start had. `typed` holds them as typed in Steam's launch options, when they are.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Credit {
    pub(super) names: Vec<String>,
    pub(super) typed: Vec<String>,
    /// The names come from the clean runs only: a short start that got past the old crash point
    /// had a different setup.
    pub(super) clean_runs_only: bool,
}

pub(super) fn add_factor(
    out: &mut Vec<(String, Option<String>)>,
    name: String,
    typed: Option<String>,
) {
    match out.iter_mut().find(|x| x.0 == name) {
        Some(x) if x.1.is_none() => x.1 = typed,
        Some(_) => {}
        None => out.push((name, typed)),
    }
}

/// One start's changes, by plain name: CachyPlay's fixes (from its launch record), the options in
/// Steam's launch line, and the Proton build. `-dx12` typed in Steam and CachyPlay's "Start in
/// Direct3D 12" get the same name, so they count as the same thing.
/// The graphics mode the game's own log shows for a start: the log last written while it ran
/// (or within two minutes of it ending). Only the last two starts have one.
pub fn graphics_for(ev: &Evidence, s: &Session) -> Option<String> {
    ev.run_graphics
        .iter()
        .find(|(at, _)| *at >= s.start && s.end.is_none_or(|e| *at <= e + crate::clock::secs(120)))
        .map(|x| x.1.clone())
}

pub(super) fn factors(ev: &Evidence, s: &Session) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    if let Some(l) = launch_for(ev, s) {
        for a in &l.applied {
            if let Some(label) = a.strip_prefix("Fix: ") {
                // One-start diagnostics change nothing about the game ("(temporary)" before beta.35).
                if !label.contains("(temporary)") && !label.contains("(next start only)") {
                    add_factor(&mut out, label.to_string(), None);
                }
            }
        }
    }
    // An option the game's engine ignores (`-dx12` for a Unity game) changed nothing.
    for a in s.args.iter().filter(|a| crate::engine::reads(ev.engine, a)) {
        add_factor(&mut out, option_name(a), Some(a.clone()));
    }
    for kv in &s.settings {
        add_factor(&mut out, kv.clone(), Some(kv.clone()));
    }
    // What the game's own log says it ran in beats what was asked for: -dx12 typed for a game
    // that doesn't read it still starts in Direct3D 11.
    if let Some(g) = graphics_for(ev, s) {
        let mode = format!("Start in {g}");
        out.retain(|x| !x.0.starts_with("Start in ") || x.0 == mode);
        if g != "Direct3D 11" && !out.iter().any(|x| x.0 == mode) {
            add_factor(&mut out, mode, None);
        }
    }
    if let Some(t) = &s.tool {
        let shown = ev
            .tools
            .iter()
            .find(|x| x.name == *t || x.folder == *t)
            .map(|x| x.display.clone())
            .unwrap_or_else(|| crate::compat::friendly(t));
        add_factor(&mut out, format!("Switch to {shown}"), None);
    }
    out
}

pub(super) fn credit(
    ev: &Evidence,
    all: &[Start],
    needed: i64,
    range: Option<(i64, i64)>,
    now: DateTime,
) -> Option<Credit> {
    let froze = froze_lately(ev, now);
    let bad: Vec<&Start> = all
        .iter()
        .filter(|s| s.session.start > now - crate::clock::days(LOOKBACK_DAYS) && s.bad())
        .collect();
    let last_bad = bad.iter().map(|s| s.session.start).max()?;
    // A start that got well past the point where it used to crash says something, even if it's
    // too short to count as a clean run.
    let past = range
        .map(|(_, hi)| (3 * hi).max(hi + 20))
        .unwrap_or(needed)
        .min(needed);
    let good: Vec<&Start> = all
        .iter()
        .filter(|s| {
            s.session.start > last_bad
                && s.session.end.is_some()
                && !s.bad()
                && !needs_answer(s, froze)
                && s.secs().unwrap_or(0) >= past
        })
        .collect();
    if !good
        .iter()
        .any(|s| s.secs().unwrap_or(0) >= needed.min(history::PLAYED))
    {
        return None;
    }
    // A bad start counts against a change in the form it had then: a black screen with
    // CachyPlay's "Start in Direct3D 12" says nothing about -dx12 typed in Steam, which a game can
    // handle differently.
    let in_bad: std::collections::BTreeSet<(String, bool)> = bad
        .iter()
        .flat_map(|s| factors(ev, s.session))
        .map(|x| (x.0, x.1.is_some()))
        .collect();
    let each: Vec<Vec<(String, Option<String>)>> =
        good.iter().map(|s| factors(ev, s.session)).collect();
    let newest = each.last()?;
    let shared = |set: &[&Vec<(String, Option<String>)>]| -> Vec<String> {
        set[0]
            .iter()
            .map(|x| x.0.clone())
            .filter(|n| {
                let typed_now = newest.iter().any(|x| &x.0 == n && x.1.is_some());
                !in_bad.contains(&(n.clone(), typed_now))
            })
            .filter(|n| set.iter().all(|f| f.iter().any(|x| &x.0 == n)))
            .collect()
    };
    let mut names = shared(&each.iter().collect::<Vec<_>>());
    let mut clean_runs_only = false;
    if names.is_empty() {
        // A short start that only got past the old crash point can have had a different setup
        // (a 39-second try in Direct3D 12). Hours of clean runs say more: credit what they share.
        let clean: Vec<&Vec<(String, Option<String>)>> = good
            .iter()
            .zip(&each)
            .filter(|(s, _)| s.secs().unwrap_or(0) >= needed.min(history::PLAYED))
            .map(|(_, f)| f)
            .collect();
        if clean.len() < each.len() && !clean.is_empty() {
            names = shared(&clean);
            clean_runs_only = !names.is_empty();
        }
    }
    if names.is_empty() {
        // The clean starts don't share any change: several went in together and were mixed.
        let mixed: std::collections::BTreeSet<&String> =
            each.iter().flatten().map(|x| &x.0).collect();
        return (mixed.len() >= 2).then(|| Credit {
            names: Vec::new(),
            typed: Vec::new(),
            clean_runs_only: false,
        });
    }
    let typed = names
        .iter()
        .filter_map(|n| newest.iter().find(|x| &x.0 == n).and_then(|x| x.1.clone()))
        .collect();
    Some(Credit {
        names,
        typed,
        clean_runs_only,
    })
}
