// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a game stands, step by step, and the timeline behind it.
//!
//! Status steps after a change (a fix, your own settings, or a Proton switch):
//!   Testing the fix → Seems to work (1 clean run) → Works with a fix (3 clean runs, or 2 adding up
//!   to an hour). Any graphics crash after the change → Not working again.
//! A clean run lasts twice as long as the longest recent crash took (at least 10 minutes, at most
//! 60; 20 when there's no crash to compare with), and ends without a graphics driver crash. When
//! the problem only happens online, only online starts count.
//! Crashes from before the change stay in the history but no longer make the game red.
//!
//! Every start in Steam's log counts, whether or not CachyPlay was on for it.

use crate::advice::{Evidence, Light};
use crate::clock::DateTime;
use crate::crashmatch::Session;
use crate::history::{self, Outcome};
use crate::notes::RunNote;
use serde::Serialize;

pub const MIN_CLEAN: i64 = 10 * 60;
pub const MAX_CLEAN: i64 = 60 * 60;
pub const DEFAULT_CLEAN: i64 = 20 * 60;
/// Runs needed for "Works with a fix" (or 2 adding up to an hour).
pub const RUNS_FOR_WORKS: usize = 3;
/// Crashes older than this don't set the clean-run length.
const LOOKBACK_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    NotWorking,
    Testing,
    SeemsToWork,
    WorksWithFix,
    RunsFine,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub stage: Stage,
    pub light: Light,
    /// "Works with a fix: Start in Direct3D 12"
    pub headline: String,
    /// "3 clean runs since Nov 25 (2 h 10 min)."
    pub detail: Option<String>,
    /// The change being tested, if any.
    pub fix_label: Option<String>,
    #[serde(skip)]
    pub changed_at: Option<DateTime>,
    pub needed_secs: i64,
    /// "18 min without a crash (it used to crash within 3–9 min)"
    pub needed_text: String,
    pub clean_runs: usize,
    pub clean_secs: i64,
    pub playing_secs: Option<i64>,
    /// The start going on now uses the fix being tested, so it can count once it ends.
    pub playing_counts: bool,
    pub online_only: bool,
    /// Start time of the newest ended start that needs "Was that online?" answered.
    pub ask_online: Option<String>,
    /// Set when the fix is something typed into Steam's own launch options (like `-dx12`) that
    /// CachyPlay never applied: the options, as typed.
    pub steam_fix: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RunRow {
    /// Start time as "2026-11-25T19:20:06" (the key for notes).
    pub start: String,
    pub secs: Option<i64>,
    pub running: bool,
    /// "crash", "fine", "short", "didnt_start", "running", "ok", "problem"
    pub outcome: &'static str,
    /// The game's own options in Steam's launch line for this start (settings and `-flags`).
    pub steam_options: Vec<String>,
    /// "Graphics crash after 4 min", "Ran fine · 45 min", "Didn't start (closed after 0 s)"
    pub text: String,
    pub tool: Option<String>,
    /// The graphics mode the game's own log shows for this start ("Direct3D 12"), when known.
    pub graphics: Option<String>,
    /// Fixes and settings CachyPlay applied to this start (empty if CachyPlay was off).
    pub applied: Vec<String>,
    pub through_cachyplay: bool,
    /// CachyPlay was off, but the fix being tested was in Steam's launch options.
    pub fix_in_steam: bool,
    pub gpu: Option<String>,
    pub gpu_integrated: bool,
    /// "✓ clean run 1 of 3", "too short to count", "offline, doesn't count for this problem"
    pub counts: Option<String>,
    pub note: Option<RunNote>,
    /// Plain-words crash message for the details.
    pub crash_detail: Option<String>,
    pub exit_code: Option<i32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Item {
    Run(Box<RunRow>),
    Event {
        at: String,
        text: String,
        what: &'static str,
    },
}

struct Start<'a> {
    session: &'a Session,
    outcome: Outcome,
    /// Seconds from start to the first graphics crash in it.
    crash_after: Option<i64>,
    note: Option<&'a RunNote>,
}

impl Start<'_> {
    fn secs(&self) -> Option<i64> {
        self.session.duration().map(|d| d.as_secs().max(0))
    }
    fn bad(&self) -> bool {
        self.outcome == Outcome::Crashed || self.note.is_some_and(|n| n.graphics_problem())
    }
}

fn starts<'a>(ev: &'a Evidence) -> Vec<Start<'a>> {
    let crashes: Vec<_> = ev.events.iter().collect();
    history::runs(&ev.sessions, &ev.app_id, &crashes)
        .into_iter()
        .map(|r| {
            let s = r.session;
            let crash_after = ev
                .events
                .iter()
                .filter(|c| c.app_id.as_deref() == Some(ev.app_id.as_str()))
                .filter(|c| {
                    c.at >= s.start - crate::clock::secs(5)
                        && s.end.is_none_or(|e| c.at <= e + crate::clock::secs(90))
                })
                .map(|c| crate::clock::between(s.start, c.at).as_secs().max(0))
                .min();
            Start {
                session: s,
                outcome: r.outcome,
                crash_after,
                note: ev.notes.get(s.start),
            }
        })
        .collect()
}

/// How a start relates to the CachyPlay fix being tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FixUse {
    /// CachyPlay started the game, so it added the fix (or it's not a CachyPlay fix).
    Used,
    /// CachyPlay was off, but the fix was in Steam's own launch options: it counts too.
    InSteam,
    /// CachyPlay knows it was off for this start and the fix wasn't in Steam: doesn't count.
    NotUsed,
}

/// CachyPlay's launch record for a start, if it started it.
fn launch_for<'a>(ev: &'a Evidence, s: &Session) -> Option<&'a crate::wrapper::LaunchRecord> {
    ev.launches.iter().find(|l| {
        l.app_id == ev.app_id
            && crate::clock::wall(&l.started_at)
                .is_some_and(|d| crate::clock::between(s.start, d).as_secs().abs() <= 10)
    })
}

/// Whether the fix being tested was used for this start. A Proton switch lives in Steam and always
/// counts. Without any CachyPlay launch record for the game, CachyPlay can't tell, and the start
/// counts as before.
fn fix_use(ev: &Evidence, s: &Session, fixes: &[&crate::fixes::Fix]) -> FixUse {
    if fixes.is_empty()
        || launch_for(ev, s).is_some()
        || !ev.launches.iter().any(|l| l.app_id == ev.app_id)
    {
        return FixUse::Used;
    }
    let there = |fix: &crate::fixes::Fix| {
        fix.env
            .iter()
            .all(|(k, v)| s.settings.iter().any(|x| x == &format!("{k}={v}")))
            && fix
                .args
                .iter()
                .all(|a| s.args.iter().any(|x| same_option(a, x)))
    };
    if fixes.iter().all(|f| there(f)) {
        FixUse::InSteam
    } else {
        FixUse::NotUsed
    }
}

/// Spellings games accept for the same graphics mode count as the same option, so `-dx12` typed
/// in Steam matches CachyPlay's `-force-d3d12`.
pub fn same_option(a: &str, b: &str) -> bool {
    const SAME: &[&[&str]] = &[
        &["-force-d3d12", "-dx12", "-d3d12", "-force-dx12"],
        &["-force-d3d11", "-dx11", "-d3d11", "-force-dx11"],
        &["-force-vulkan", "-vulkan", "-vk"],
    ];
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    a == b
        || SAME
            .iter()
            .any(|g| g.contains(&a.as_str()) && g.contains(&b.as_str()))
}

/// A fix's name for the game list: "Start in Direct3D 12" → "Direct3D 12".
pub fn fix_short(label: &str) -> String {
    if label == SEVERAL {
        return "several changes".into();
    }
    if label.starts_with("Your settings") {
        return "your own settings".into();
    }
    // "Start in Direct3D 12 or Switch to GE-Proton11-12" → "Direct3D 12 or GE-Proton11-12"
    let short = |part: &str| {
        part.trim_start_matches("Start in ")
            .trim_start_matches("Switch to ")
            .trim_start_matches("Turn on ")
            .to_string()
    };
    label
        .split(" or ")
        .map(|p| p.split(", ").map(short).collect::<Vec<_>>().join(", "))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// Every fix CachyPlay adds when the game starts (settings or game options), while a change is
/// being tested. Empty for a Proton switch on its own: that lives in Steam and always counts.
fn tested_fixes(ev: &Evidence, testing: bool) -> Vec<&crate::fixes::Fix> {
    if !testing {
        return vec![];
    }
    ev.fixes
        .fixes
        .iter()
        .filter(|f| !f.temporary && (!f.env.is_empty() || !f.args.is_empty()))
        .collect()
}

/// A plain name for something typed into Steam's launch options: `-dx12` is "Start in Direct3D 12".
pub fn option_name(opt: &str) -> String {
    for (probe, name) in [
        ("-force-d3d12", "Start in Direct3D 12"),
        ("-force-d3d11", "Start in Direct3D 11"),
        ("-force-vulkan", "Start in Vulkan"),
    ] {
        if same_option(probe, opt) {
            return name.into();
        }
    }
    opt.to_string()
}

/// Launch options a start had that an earlier (bad) start didn't.
fn new_options(now: &Session, before: &Session) -> Vec<String> {
    let args = now
        .args
        .iter()
        .filter(|a| !before.args.iter().any(|b| same_option(a, b)));
    let settings = now.settings.iter().filter(|x| !before.settings.contains(x));
    args.chain(settings).cloned().collect()
}

fn has_options(s: &Session, opts: &[String]) -> bool {
    opts.iter()
        .all(|o| s.args.iter().any(|a| same_option(a, o)) || s.settings.contains(o))
}

fn mins(secs: i64) -> String {
    history::duration_text(crate::clock::secs(secs))
}

/// The clean-run length for this game, and the longest recent crash time it's based on.
pub fn clean_length(ev: &Evidence, now: DateTime) -> (i64, Option<(i64, i64)>) {
    let times: Vec<i64> = starts(ev)
        .iter()
        .filter(|s| s.session.start > now - crate::clock::days(LOOKBACK_DAYS))
        .filter_map(|s| {
            s.crash_after
                .or_else(|| s.bad().then(|| s.secs()).flatten())
        })
        .collect();
    match (times.iter().min(), times.iter().max()) {
        (Some(&lo), Some(&hi)) => ((2 * hi).clamp(MIN_CLEAN, MAX_CLEAN), Some((lo, hi))),
        _ => (DEFAULT_CLEAN, None),
    }
}

/// The newest change being tested: (label, when).
fn change(ev: &Evidence) -> Option<(String, DateTime)> {
    let parse = |s: &str| crate::clock::wall(s);
    let mut best: Option<(String, DateTime)> = ev
        .fixes
        .fixes
        .iter()
        .filter(|f| !f.temporary)
        .filter_map(|f| Some((f.label.clone(), parse(&f.applied_at)?)))
        .max_by_key(|x| x.1);
    if let (Some(tool), Some(at)) = (&ev.switched_tool, ev.switched_at) {
        if best.as_ref().is_none_or(|b| at > b.1) {
            best = Some((format!("Switch to {}", crate::compat::friendly(tool)), at));
        }
    }
    best
}

/// Every change made between the last start before the newest change and now. More than one means
/// CachyPlay can't tell which one helped.
fn changes_together(ev: &Evidence, newest: DateTime) -> Vec<String> {
    let parse = |s: &str| crate::clock::wall(s);
    let since = ev
        .sessions
        .iter()
        .filter(|s| s.app_id == ev.app_id && s.start < newest)
        .map(|s| s.start)
        .max();
    let after = |t: DateTime| since.is_none_or(|s| t > s);
    let mut v: Vec<(DateTime, String)> = ev
        .fixes
        .fixes
        .iter()
        .filter(|f| !f.temporary)
        .filter_map(|f| Some((parse(&f.applied_at)?, f.label.clone())))
        .filter(|(t, _)| after(*t))
        .collect();
    if let (Some(tool), Some(at)) = (&ev.switched_tool, ev.switched_at) {
        if after(at) {
            v.push((at, format!("Switch to {}", crate::compat::friendly(tool))));
        }
    }
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

pub fn progress(ev: &Evidence, now: DateTime) -> Progress {
    let all = starts(ev);
    let (needed, range) = clean_length(ev, now);
    let needed_text = match range {
        Some((lo, hi)) if lo == hi => format!(
            "{} without a crash (it used to crash after {})",
            mins(needed),
            mins(hi)
        ),
        Some((lo, hi)) if hi < 60 => format!(
            "{} without a crash (it used to crash within {lo}–{hi} s)",
            mins(needed)
        ),
        Some((lo, hi)) => format!(
            "{} without a crash (it used to crash within {}–{})",
            mins(needed),
            mins(lo),
            mins(hi)
        ),
        None => format!("{} without a crash", mins(needed)),
    };
    let online_only = ev.notes.online_only;
    let counts_mode = |s: &Start| !online_only || s.note.and_then(|n| n.online) == Some(true);
    let changed = change(ev);
    let credit = credit(ev, &all, needed, range, now);
    // When what made the difference is in Steam's own launch options, every start uses it, so
    // starts with CachyPlay off count too.
    let in_steam = credit
        .as_ref()
        .is_some_and(|c| !c.names.is_empty() && c.typed.len() == c.names.len());
    let fixes = tested_fixes(ev, changed.is_some() && !in_steam);
    let after: Vec<&Start> = all
        .iter()
        .filter(|s| changed.as_ref().is_none_or(|c| s.session.start > c.1))
        .filter(|s| fix_use(ev, s.session, &fixes) != FixUse::NotUsed)
        .collect();
    let running = all.iter().rev().find(|s| {
        s.session.end.is_none()
            && crate::clock::between(s.session.start, now) < crate::clock::hours(12)
    });
    let playing = running.map(|s| crate::clock::between(s.session.start, now).as_secs().max(0));
    // Whether the start going on now will count once it ends: the fix is used (through CachyPlay
    // or typed into Steam) and, for an online-only problem, it isn't known yet to be offline.
    let playing_counts = running.is_some_and(|s| {
        fix_use(ev, s.session, &fixes) != FixUse::NotUsed
            && (!online_only || s.note.and_then(|n| n.online) != Some(false))
    });
    let ended_after: Vec<&&Start> = after.iter().filter(|s| s.session.end.is_some()).collect();
    let clean: Vec<&&&Start> = ended_after
        .iter()
        .filter(|s| !s.bad() && counts_mode(s) && s.secs().unwrap_or(0) >= needed)
        .collect();
    let clean_secs: i64 = ended_after
        .iter()
        .filter(|s| !s.bad() && counts_mode(s) && s.secs().unwrap_or(0) >= 15)
        .filter_map(|s| s.secs())
        .sum();
    let ask_online = online_only
        .then(|| {
            ended_after
                .iter()
                .rev()
                .find(|s| !s.bad() && s.note.and_then(|n| n.online).is_none())
        })
        .flatten()
        .map(|s| crate::notes::key(s.session.start));
    let day = |t: DateTime| t.strftime("%b %-d").to_string();
    let mut p = Progress {
        stage: Stage::Unknown,
        light: Light::Grey,
        headline: String::new(),
        detail: None,
        fix_label: changed.as_ref().map(|c| c.0.clone()),
        changed_at: changed.as_ref().map(|c| c.1),
        needed_secs: needed,
        needed_text,
        clean_runs: clean.len(),
        clean_secs,
        playing_secs: playing,
        playing_counts,
        online_only,
        ask_online,
        steam_fix: None,
    };
    let set = |p: &mut Progress, stage, light, headline: String, detail: Option<String>| {
        p.stage = stage;
        p.light = light;
        p.headline = headline;
        p.detail = detail;
    };

    if let Some((label, at)) = &changed {
        let together = changes_together(ev, *at);
        let shown = if together.len() > 1 {
            format!(
                "{} changes at once ({})",
                together.len(),
                together.join(", ")
            )
        } else {
            label.clone()
        };
        let label = &shown;
        let verdict = ev
            .fixes
            .fixes
            .iter()
            .find(|f| Some(&f.label) == changed.as_ref().map(|c| &c.0))
            .and_then(|f| f.verdict);
        let bad_after = after.iter().filter(|s| s.bad()).count();
        if verdict == Some(false) {
            set(
                &mut p,
                Stage::NotWorking,
                Light::Red,
                format!("You said \"{label}\" didn't help"),
                Some("Undo it and try the next suggestion.".into()),
            );
        } else if bad_after > 0 {
            set(
                &mut p,
                Stage::NotWorking,
                Light::Red,
                format!("Crashed again after \"{label}\""),
                Some(format!(
                    "{} since {}. It may not be the cause; try the next suggestion.",
                    history_count(bad_after, "bad start"),
                    day(*at)
                )),
            );
        } else if verdict == Some(true) {
            set(
                &mut p,
                Stage::WorksWithFix,
                Light::Green,
                format!("Works with a fix: {label}"),
                Some("You confirmed it works.".into()),
            );
        } else if clean.len() >= RUNS_FOR_WORKS || (clean.len() >= 2 && clean_secs >= 3600) {
            // Checked before "playing now": a game that works doesn't go back to testing each
            // time it's played.
            set(
                &mut p,
                Stage::WorksWithFix,
                Light::Green,
                format!("Works with a fix: {label}"),
                Some(format!(
                    "{} since {} ({} in all).",
                    history_count(clean.len(), "clean run"),
                    day(*at),
                    mins(clean_secs)
                )),
            );
        } else if let Some(secs) = playing.filter(|_| after.iter().any(|s| s.session.end.is_none()))
        {
            set(
                &mut p,
                Stage::Testing,
                Light::Yellow,
                format!("Testing the fix: {label}"),
                Some(format!("Playing now, {} of {}.", mins(secs), mins(needed))),
            );
        } else if !clean.is_empty() || clean_secs >= needed {
            let left = RUNS_FOR_WORKS - clean.len().min(RUNS_FOR_WORKS);
            set(
                &mut p,
                Stage::SeemsToWork,
                Light::Yellow,
                format!("Seems to work: {label}"),
                Some(format!(
                    "{} without a crash since {}. {} more to be sure.",
                    mins(clean_secs),
                    day(*at),
                    history_count(left.max(1), "clean run")
                )),
            );
        } else if !ended_after.is_empty() {
            set(
                &mut p,
                Stage::Testing,
                Light::Yellow,
                format!("Testing the fix: {label}"),
                Some(format!(
                    "No crash so far, but too short to count yet ({} of {}).",
                    mins(clean_secs),
                    mins(needed)
                )),
            );
        } else {
            let msg = format!(
                "Applied {}. Start the game to try it: a clean run is {}.",
                day(*at),
                p.needed_text
            );
            set(
                &mut p,
                Stage::Testing,
                Light::Yellow,
                format!("Testing the fix: {label}"),
                Some(msg),
            );
        }
        apply_credit(&mut p, credit.as_ref());
        return p;
    }

    // No change being tested: judge by the latest starts.
    let last_bad = all.iter().rev().find(|s| s.bad()).map(|s| s.session.start);
    let clean_since_bad = all
        .iter()
        .filter(|s| last_bad.is_none_or(|b| s.session.start > b))
        .filter(|s| {
            s.session.end.is_some()
                && !s.bad()
                && counts_mode(s)
                && s.secs().unwrap_or(0) >= needed.min(history::PLAYED)
        })
        .count();
    let recent_bad = last_bad.filter(|b| *b > now - crate::clock::days(LOOKBACK_DAYS));
    if let (Some(secs), None) = (playing, recent_bad) {
        // Nothing has gone wrong lately, so there's nothing to test: it's just being played.
        let ran_before = all
            .iter()
            .any(|s| s.session.end.is_some() && s.secs().unwrap_or(0) >= history::SHORT);
        set(
            &mut p,
            if ran_before {
                Stage::RunsFine
            } else {
                Stage::Unknown
            },
            if ran_before {
                Light::Green
            } else {
                Light::Grey
            },
            "Playing now".into(),
            Some(format!("{} so far.", mins(secs))),
        );
    } else if let Some(secs) = playing {
        set(
            &mut p,
            Stage::Testing,
            if last_bad.is_some() && clean_since_bad == 0 {
                Light::Red
            } else {
                Light::Yellow
            },
            "Playing now".into(),
            Some(format!("{} so far.", mins(secs))),
        );
        if last_bad.is_some() {
            p.detail = Some(format!("{} so far; {}.", mins(secs), p.needed_text));
        }
    } else if let Some(b) = last_bad.filter(|b| *b > now - crate::clock::days(LOOKBACK_DAYS)) {
        // It crashed, then launch options were added in Steam, and it has run clean with them:
        // that's a fix too, whoever typed it.
        let bad_start = all.iter().rev().find(|s| s.bad());
        let qualifies = |s: &&Start| {
            s.session.start > b
                && s.session.end.is_some()
                && !s.bad()
                && counts_mode(s)
                && s.secs().unwrap_or(0) >= needed.min(history::PLAYED)
        };
        let opts = all
            .iter()
            .rev()
            .find(|s| qualifies(s))
            .zip(bad_start)
            .map(|(good, bad)| new_options(good.session, bad.session))
            .unwrap_or_default();
        let with_opts: Vec<&Start> = all
            .iter()
            .filter(|s| qualifies(s) && has_options(s.session, &opts))
            .collect();
        if !opts.is_empty() && !with_opts.is_empty() {
            let label = opts
                .iter()
                .map(|o| option_name(o))
                .collect::<Vec<_>>()
                .join(", ");
            let typed = opts.join(" ");
            let secs: i64 = with_opts.iter().filter_map(|s| s.secs()).sum();
            p.fix_label = Some(label.clone());
            p.steam_fix = Some(typed.clone());
            p.changed_at = with_opts
                .first()
                .map(|s| s.session.start - crate::clock::secs(1));
            p.clean_runs = with_opts.len();
            p.clean_secs = secs;
            let n = history_count(with_opts.len(), "clean run");
            if with_opts.len() >= RUNS_FOR_WORKS || (with_opts.len() >= 2 && secs >= 3600) {
                set(
                    &mut p,
                    Stage::WorksWithFix,
                    Light::Green,
                    format!("Works with a fix: {label}"),
                    Some(format!(
                        "{n} with {typed} in Steam's launch options since the last problem on {}.",
                        day(b)
                    )),
                );
            } else {
                set(
                    &mut p,
                    Stage::SeemsToWork,
                    Light::Yellow,
                    format!("Seems to work: {label}"),
                    Some(format!(
                        "{n} with {typed} in Steam's launch options since the last problem on {}. {} more to be sure.",
                        day(b),
                        history_count(RUNS_FOR_WORKS.saturating_sub(with_opts.len()), "clean run")
                    )),
                );
            }
        } else if clean_since_bad > 0 {
            set(
                &mut p,
                Stage::RunsFine,
                Light::Green,
                "Runs fine again".into(),
                Some(format!(
                    "{} since the last problem on {}.",
                    history_count(clean_since_bad, "clean run"),
                    day(b)
                )),
            );
        } else {
            set(
                &mut p,
                Stage::NotWorking,
                Light::Red,
                "Not working".into(),
                None,
            );
        }
    } else if all
        .iter()
        .any(|s| s.session.end.is_some() && s.secs().unwrap_or(0) >= history::SHORT)
    {
        set(
            &mut p,
            Stage::RunsFine,
            Light::Green,
            "Runs fine".into(),
            None,
        );
    } else if !all.is_empty() {
        set(
            &mut p,
            Stage::Unknown,
            Light::Grey,
            "Not enough play to tell".into(),
            None,
        );
    } else {
        set(
            &mut p,
            Stage::Unknown,
            Light::Grey,
            "Not played since CachyPlay started watching".into(),
            None,
        );
    }
    apply_credit(&mut p, credit.as_ref());
    p
}

/// Say what made the difference when the starts show it: often not the newest change.
fn apply_credit(p: &mut Progress, credit: Option<&Credit>) {
    if matches!(p.stage, Stage::SeemsToWork | Stage::WorksWithFix) && p.steam_fix.is_none() {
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
                            "{} Every start since the last crash had these, so CachyPlay can't tell which one helped.",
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
const SEVERAL: &str = "several changes went in together";

/// What made the difference: things every start that got past the old crash point had, and no
/// crashing start had. `typed` holds them as typed in Steam's launch options, when they are.
#[derive(Debug, Clone, PartialEq)]
struct Credit {
    names: Vec<String>,
    typed: Vec<String>,
}

fn add_factor(out: &mut Vec<(String, Option<String>)>, name: String, typed: Option<String>) {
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

fn factors(ev: &Evidence, s: &Session) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    if let Some(l) = launch_for(ev, s) {
        for a in &l.applied {
            if let Some(label) = a.strip_prefix("Fix: ") {
                if !label.contains("(temporary)") {
                    add_factor(&mut out, label.to_string(), None);
                }
            }
        }
    }
    for a in &s.args {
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

fn credit(
    ev: &Evidence,
    all: &[Start],
    needed: i64,
    range: Option<(i64, i64)>,
    now: DateTime,
) -> Option<Credit> {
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
    let names: Vec<String> = each[0]
        .iter()
        .map(|x| x.0.clone())
        .filter(|n| {
            let typed_now = newest.iter().any(|x| &x.0 == n && x.1.is_some());
            !in_bad.contains(&(n.clone(), typed_now))
        })
        .filter(|n| each.iter().all(|f| f.iter().any(|x| &x.0 == n)))
        .collect();
    if names.is_empty() {
        // The clean starts don't share any change: several went in together and were mixed.
        let mixed: std::collections::BTreeSet<&String> =
            each.iter().flatten().map(|x| &x.0).collect();
        return (mixed.len() >= 2).then(|| Credit {
            names: Vec::new(),
            typed: Vec::new(),
        });
    }
    let typed = names
        .iter()
        .filter_map(|n| newest.iter().find(|x| &x.0 == n).and_then(|x| x.1.clone()))
        .collect();
    Some(Credit { names, typed })
}

fn history_count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The game's starts, newest first, with dividers for fixes, Proton switches, driver and game
/// updates at the moment they happened.
pub fn timeline(ev: &Evidence, now: DateTime, limit: usize) -> Vec<Item> {
    let p = progress(ev, now);
    let all = starts(ev);
    let changed_at = p.changed_at;
    let fixes = tested_fixes(ev, changed_at.is_some() && p.steam_fix.is_none());
    let mut clean_n = 0;
    let mut rows: Vec<(DateTime, Item)> = Vec::new();
    for s in &all {
        let st = s.session.start;
        let secs = s.secs();
        let launch = launch_for(ev, s.session);
        let (outcome, text) = match (s.outcome, secs, s.crash_after) {
            (Outcome::Crashed, _, Some(c)) => {
                ("crash", format!("Graphics crash after {}", mins(c)))
            }
            (Outcome::Crashed, _, None) => ("crash", "Graphics crash".into()),
            (Outcome::Running, _, _)
                if s.session.end.is_none()
                    && crate::clock::between(st, now) < crate::clock::hours(12) =>
            {
                (
                    "running",
                    format!(
                        "Playing now · {}",
                        mins(crate::clock::between(st, now).as_secs())
                    ),
                )
            }
            (_, Some(x), _) if x < 15 => (
                "didnt_start",
                format!("Didn't start (closed after {})", mins(x)),
            ),
            (_, Some(x), _) if s.note.is_some_and(|n| n.graphics_problem()) => {
                ("problem", format!("Problem · {}", mins(x)))
            }
            (_, Some(x), _) if x < history::SHORT => ("short", format!("Closed after {}", mins(x))),
            (_, Some(x), _) => ("fine", format!("Ran fine · {}", mins(x))),
            _ => ("ok", "No end time in Steam's log".into()),
        };
        let after_change = changed_at.is_some_and(|c| st > c);
        let used = if after_change {
            fix_use(ev, s.session, &fixes)
        } else {
            FixUse::Used
        };
        let counts = if after_change && used == FixUse::NotUsed && s.session.end.is_some() {
            Some("CachyPlay was off, so the fix wasn't used: doesn't count".to_string())
        } else if !after_change || s.session.end.is_none() || s.bad() {
            None
        } else if p.online_only && s.note.and_then(|n| n.online) == Some(false) {
            Some("offline, doesn't count for this problem".to_string())
        } else if secs.unwrap_or(0) >= p.needed_secs
            && (!p.online_only || s.note.and_then(|n| n.online) == Some(true))
        {
            clean_n += 1;
            Some(if used == FixUse::InSteam {
                format!("✓ clean run {clean_n} of {RUNS_FOR_WORKS} (CachyPlay off, fix in Steam: counts too)")
            } else {
                format!("✓ clean run {clean_n} of {RUNS_FOR_WORKS}")
            })
        } else if p.online_only && s.note.and_then(|n| n.online).is_none() {
            Some("was it online? answer to count it".into())
        } else {
            Some(format!(
                "too short to count (needs {})",
                mins(p.needed_secs)
            ))
        };
        let crash_detail = s.crash_after.map(|_| {
            "The graphics driver stopped the game's graphics work because it stopped responding (NVIDIA Xid / GPU hang).".to_string()
        });
        rows.push((
            st,
            Item::Run(Box::new(RunRow {
                start: crate::notes::key(st),
                secs,
                running: outcome == "running",
                outcome,
                text,
                tool: s.session.tool.as_deref().map(crate::compat::friendly),
                graphics: graphics_for(ev, s.session),
                applied: launch.map(|l| l.applied.clone()).unwrap_or_default(),
                through_cachyplay: launch.is_some(),
                fix_in_steam: used == FixUse::InSteam,
                gpu: launch.and_then(|l| l.gpu.clone()),
                gpu_integrated: launch.is_some_and(|l| l.gpu_integrated == Some(true)),
                steam_options: s
                    .session
                    .settings
                    .iter()
                    .chain(s.session.args.iter())
                    .cloned()
                    .collect(),
                counts,
                note: s.note.cloned(),
                crash_detail,
                exit_code: launch.and_then(|l| l.exit_code),
            })),
        ));
    }
    let first = all.first().map(|s| s.session.start);
    let mut events: Vec<(DateTime, &'static str, String)> = Vec::new();
    let parse = |s: &str| crate::clock::wall(s);
    // On and off, from the record of tries (undone changes included).
    for t in &ev.tries.tries {
        let what = if t.id.starts_with("proton:") {
            "proton"
        } else {
            "fix"
        };
        if let Some(on) = t.on() {
            events.push((on, what, format!("Turned on: {}", t.label)));
        }
        if let Some(off) = t.off() {
            let why = match t.off_reason.as_deref() {
                Some("worse") => " (it made things worse)",
                Some("didnt_help") => " (it didn't help)",
                _ => "",
            };
            events.push((off, "off", format!("Turned off: {}{why}", t.label)));
        }
    }
    // Changes from before the record existed.
    for f in ev
        .fixes
        .fixes
        .iter()
        .filter(|f| !ev.tries.tries.iter().any(|t| t.id == f.id))
    {
        if let Some(t) = parse(&f.applied_at) {
            events.push((t, "fix", format!("Turned on: {}", f.label)));
        }
    }
    if let (Some(tool), Some(at)) = (&ev.switched_tool, ev.switched_at) {
        if !ev.tries.tries.iter().any(|t| t.id.starts_with("proton:")) {
            events.push((
                at,
                "proton",
                format!("Switched to {}", crate::compat::friendly(tool)),
            ));
        }
    }
    for u in &ev.driver_updates {
        events.push((
            u.at,
            "driver",
            format!("{} updated {} → {}", u.package, u.from, u.to),
        ));
    }
    if let Some(g) = ev.game_updated {
        events.push((g, "game", format!("{} updated by Steam", ev.game_name)));
    }
    for (t, what, text) in events {
        if first.is_some_and(|f| t >= f) {
            rows.push((
                t,
                Item::Event {
                    at: crate::notes::key(t),
                    text,
                    what,
                },
            ));
        }
    }
    rows.sort_by_key(|b| std::cmp::Reverse(b.0));
    // Keep `limit` starts (and the events between them).
    let mut out = Vec::new();
    let mut n = 0;
    for (_, item) in rows {
        if matches!(item, Item::Run(_)) {
            if n == limit {
                break;
            }
            n += 1;
        }
        out.push(item);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn several_changes_at_once_are_named_and_short_runs_add_up() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.fixes.fixes.push(Fix {
            id: "shader_cache".into(),
            label: "Fresh shader cache".into(),
            applied_at: "2026-11-25T19:01:00-08:00".into(),
            ..Default::default()
        });
        let p = progress(&ev, t(NOW));
        assert!(
            p.headline
                .contains("2 changes at once (Start in Direct3D 12, Fresh shader cache)"),
            "{}",
            p.headline
        );
        // SHRED: a 170-second clean start counts its real time.
        ev.sessions.push(session("2026-11-25 20:00:00", 3));
        let p = progress(&ev, t(NOW));
        assert_eq!(p.clean_secs, 180);
    }

    use super::*;
    use crate::crashmatch::{CrashEvent, GpuFault};
    use crate::fixes::{Fix, GameFixes};

    fn t(s: &str) -> DateTime {
        crate::clock::parse(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }
    fn session(start: &str, mins: i64) -> Session {
        Session {
            app_id: "1".into(),
            start: t(start),
            end: Some(t(start) + crate::clock::mins(mins)),
            source: "Steam",
            tool: Some("proton-cachyos".into()),
            settings: vec![],
            args: vec![],
        }
    }
    fn crash(at: &str) -> CrashEvent {
        CrashEvent {
            at: t(at),
            app_id: Some("1".into()),
            faults: vec![GpuFault {
                at: t(at),
                xid: Some(109),
                ..Default::default()
            }],
        }
    }
    fn halo() -> Evidence {
        // Crashes 4, 3 and 9 minutes in: a clean run needs 18 minutes.
        Evidence {
            app_id: "1".into(),
            game_name: "Halo".into(),
            sessions: vec![
                session("2026-11-25 16:00:00", 5),
                session("2026-11-25 17:00:00", 4),
                session("2026-11-25 18:00:00", 10),
            ],
            events: vec![
                crash("2026-11-25 16:04:00"),
                crash("2026-11-25 17:03:00"),
                crash("2026-11-25 18:09:00"),
            ],
            ..Default::default()
        }
    }
    fn with_fix(mut ev: Evidence, at: &str) -> Evidence {
        ev.fixes = GameFixes {
            app_id: "1".into(),
            fixes: vec![Fix {
                id: "d3d12".into(),
                label: "Start in Direct3D 12".into(),
                applied_at: format!("{}-08:00", t(at).strftime("%Y-%m-%dT%H:%M:%S")),
                ..Default::default()
            }],
        };
        ev
    }
    const NOW: &str = "2026-11-26 12:00:00";

    #[test]
    fn clean_run_is_twice_the_longest_crash() {
        let ev = halo();
        let p = progress(&ev, t(NOW));
        assert_eq!(p.needed_secs, 18 * 60);
        assert!(
            p.needed_text.contains("within 3 min–9 min"),
            "{}",
            p.needed_text
        );
        assert_eq!(p.stage, Stage::NotWorking);
        assert_eq!(p.light, Light::Red);
        // Limits: never under 10 minutes or over an hour.
        let mut quick = halo();
        quick.events = vec![crash("2026-11-25 16:00:20")];
        assert_eq!(progress(&quick, t(NOW)).needed_secs, MIN_CLEAN);
        let none = Evidence {
            app_id: "1".into(),
            ..Default::default()
        };
        assert_eq!(progress(&none, t(NOW)).needed_secs, DEFAULT_CLEAN);
    }

    #[test]
    fn steps_from_testing_to_works_with_a_fix() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        // Old crashes don't count any more: testing, not red.
        let p = progress(&ev, t(NOW));
        assert_eq!((p.stage, p.light), (Stage::Testing, Light::Yellow));
        assert!(p.headline.contains("Start in Direct3D 12"));
        // Playing now.
        ev.sessions.push(Session {
            end: None,
            ..session("2026-11-26 11:48:00", 0)
        });
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::Testing);
        assert!(
            p.detail
                .as_deref()
                .unwrap()
                .starts_with("Playing now, 12 min of 18 min"),
            "{:?}",
            p.detail
        );
        ev.sessions.pop();
        // Too short to count.
        ev.sessions.push(session("2026-11-25 19:10:00", 12));
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::Testing);
        // One clean run: seems to work.
        ev.sessions.push(session("2026-11-25 20:00:00", 25));
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
        // Two more clean runs: works with a fix.
        ev.sessions.push(session("2026-11-25 21:00:00", 20));
        ev.sessions.push(session("2026-11-25 22:00:00", 20));
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::WorksWithFix);
        assert_eq!(p.headline, "Works with a fix: Start in Direct3D 12");
        assert_eq!(
            p.light,
            Light::Green,
            "working with a fix is green, not amber"
        );
        assert_eq!(fix_short(&p.fix_label.clone().unwrap()), "Direct3D 12");
        // A new crash after the fix: not working again.
        ev.sessions.push(session("2026-11-26 10:00:00", 8));
        ev.events.push(crash("2026-11-26 10:07:00"));
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::NotWorking);
    }

    #[test]
    fn cachyplay_off_starts_count_only_when_the_fix_is_in_steam() {
        // Moon Sweepers: CachyPlay applies -force-d3d12. CachyPlay has started the game before.
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.fixes.fixes[0].args = vec!["-force-d3d12".into()];
        let launch = |at: &str| crate::wrapper::LaunchRecord {
            app_id: "1".into(),
            started_at: format!("{}-08:00", t(at).strftime("%Y-%m-%dT%H:%M:%S")),
            ..Default::default()
        };
        ev.launches = vec![launch("2026-11-25 18:00:00")];
        // Three long runs with CachyPlay off and nothing in Steam: the fix wasn't used.
        for at in [
            "2026-11-25 20:00:00",
            "2026-11-25 21:00:00",
            "2026-11-25 22:00:00",
        ] {
            ev.sessions.push(session(at, 30));
        }
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::Testing, "{p:?}");
        assert_eq!(p.clean_runs, 0);
        let rows = timeline(&ev, t(NOW), 20);
        assert!(rows.iter().any(|r| matches!(r, Item::Run(x) if x.counts.as_deref() == Some("CachyPlay was off, so the fix wasn't used: doesn't count"))));
        // A crash with CachyPlay off and no fix doesn't count against the fix either.
        ev.sessions.push(session("2026-11-25 23:00:00", 8));
        ev.events.push(crash("2026-11-25 23:07:00"));
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::Testing);
        // With -dx12 typed in Steam they count, even though CachyPlay's spelling differs.
        for s in ev
            .sessions
            .iter_mut()
            .filter(|s| s.start > t("2026-11-25 19:30:00") && s.start < t("2026-11-25 22:30:00"))
        {
            s.args = vec!["-dx12".into()];
        }
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::WorksWithFix, "{p:?}");
        let rows = timeline(&ev, t(NOW), 20);
        assert!(rows.iter().any(|r| matches!(r, Item::Run(x) if x.fix_in_steam && x.counts.as_deref().is_some_and(|c| c.contains("counts too")))));
        // Starts through CachyPlay always count.
        let mut ev2 = with_fix(halo(), "2026-11-25 19:00:00");
        ev2.fixes.fixes[0].args = vec!["-force-d3d12".into()];
        for at in [
            "2026-11-25 20:00:00",
            "2026-11-25 21:00:00",
            "2026-11-25 22:00:00",
        ] {
            ev2.sessions.push(session(at, 30));
            ev2.launches.push(launch(at));
        }
        assert_eq!(progress(&ev2, t(NOW)).stage, Stage::WorksWithFix);
    }

    #[test]
    fn a_fix_typed_into_steam_counts_as_a_fix() {
        // Crashed, then -dx12 was typed into Steam's launch options; CachyPlay applied nothing.
        let mut ev = halo();
        for at in ["2026-11-25 20:00:00", "2026-11-25 21:00:00"] {
            let mut s = session(at, 20);
            s.args = vec!["-dx12".into()];
            ev.sessions.push(s);
        }
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
        assert_eq!(p.headline, "Seems to work: Start in Direct3D 12");
        assert_eq!(p.steam_fix.as_deref(), Some("-dx12"));
        let mut s = session("2026-11-25 22:00:00", 30);
        s.args = vec!["-dx12".into()];
        ev.sessions.push(s);
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::WorksWithFix, "{p:?}");
        assert_eq!(p.light, Light::Green);
        assert_eq!(p.headline, "Works with a fix: Start in Direct3D 12");
        assert_eq!(p.clean_runs, 3);
        // Clean runs with the same options as the crashes are still just "Runs fine again".
        let mut plain = halo();
        plain.sessions.push(session("2026-11-25 20:00:00", 30));
        let p = progress(&plain, t(NOW));
        assert_eq!(p.headline, "Runs fine again");
        assert!(p.steam_fix.is_none());
        assert_eq!(option_name("-force-vulkan"), "Start in Vulkan");
        assert_eq!(option_name("PROTON_USE_WINED3D=1"), "PROTON_USE_WINED3D=1");
    }

    #[test]
    fn every_launch_time_fix_must_be_in_steam_to_count() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.fixes.fixes[0].args = vec!["-force-d3d12".into()];
        let mut second = ev.fixes.fixes[0].clone();
        second.id = "other".into();
        second.label = "Other setting".into();
        second.args = vec![];
        second.env = [("DXVK_ASYNC".to_string(), "1".to_string())]
            .into_iter()
            .collect();
        second.applied_at = "2026-11-25T18:00:00-08:00".into();
        ev.fixes.fixes.push(second);
        ev.launches = vec![crate::wrapper::LaunchRecord {
            app_id: "1".into(),
            started_at: "2026-11-25T17:00:00-08:00".into(),
            ..Default::default()
        }];
        // -dx12 was in Steam during the crashes too, so it isn't what made the difference.
        for s in ev.sessions.iter_mut() {
            s.args = vec!["-dx12".into()];
        }
        for at in [
            "2026-11-25 20:00:00",
            "2026-11-25 21:00:00",
            "2026-11-25 22:00:00",
        ] {
            let mut s = session(at, 30);
            s.args = vec!["-dx12".into()];
            ev.sessions.push(s);
        }
        assert_eq!(
            progress(&ev, t(NOW)).clean_runs,
            0,
            "only one of the two fixes is in Steam"
        );
        for s in ev.sessions.iter_mut() {
            if !s.args.is_empty() {
                s.settings = vec!["DXVK_ASYNC=1".into()];
            }
        }
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::WorksWithFix);
    }

    /// -dx12 typed in Steam, but the game's own log says it ran in Direct3D 11: that start doesn't
    /// count as a Direct3D 12 start. A log saying Direct3D 12 counts even without an option.
    #[test]
    fn the_games_log_decides_the_graphics_mode() {
        let mut ev = Evidence {
            app_id: "1".into(),
            ..Default::default()
        };
        let mut s = session("2026-11-25 21:00:00", 0);
        s.end = Some(t("2026-11-25 22:00:00"));
        s.args = vec!["-dx12".into()];
        ev.run_graphics = vec![(t("2026-11-25 22:00:30"), "Direct3D 11".into())];
        let names: Vec<String> = factors(&ev, &s).into_iter().map(|x| x.0).collect();
        assert!(
            !names.iter().any(|n| n.contains("Direct3D 12")),
            "{names:?}"
        );
        assert_eq!(graphics_for(&ev, &s).as_deref(), Some("Direct3D 11"));
        s.args.clear();
        ev.run_graphics = vec![(t("2026-11-25 21:30:00"), "Direct3D 12".into())];
        let names: Vec<String> = factors(&ev, &s).into_iter().map(|x| x.0).collect();
        assert!(
            names.contains(&"Start in Direct3D 12".to_string()),
            "{names:?}"
        );
        // A log from another start says nothing about this one.
        ev.run_graphics = vec![(t("2026-11-26 09:00:00"), "Direct3D 12".into())];
        assert!(graphics_for(&ev, &s).is_none());
    }

    /// Two long starts after the crashes with nothing in common (a Proton switch in one, -dx12 in
    /// the other): no single change gets the credit, and the newest isn't named either.
    #[test]
    fn mixed_changes_are_called_several_changes() {
        let mut ev = Evidence {
            app_id: "1".into(),
            game_name: "Mixed".into(),
            ..Default::default()
        };
        let mut run = |at: &str, secs: i64, tool: &str, args: &[&str]| {
            let mut s = session(at, 0);
            s.end = Some(t(at) + crate::clock::secs(secs));
            s.tool = Some(tool.into());
            s.args = args.iter().map(|a| a.to_string()).collect();
            ev.sessions.push(s);
        };
        run("2026-11-25 21:04:10", 8, "proton_experimental", &[]);
        run("2026-11-25 21:06:03", 9, "proton_experimental", &[]);
        run("2026-11-25 22:00:00", 3_600, "GE-Proton11-11-x86_64", &[]);
        run(
            "2026-11-26 10:00:00",
            3_600,
            "proton_experimental",
            &["-dx12"],
        );
        for at in ["2026-11-25 21:04:18", "2026-11-25 21:06:12"] {
            ev.events.push(crash(at));
        }
        ev.switched_tool = Some("GE-Proton11-11-x86_64".into());
        ev.switched_at = Some(t("2026-11-25 21:30:00"));
        let p = progress(&ev, t("2026-11-28 17:00:00"));
        assert!(
            p.headline.ends_with(": several changes went in together"),
            "{p:?}"
        );
        assert!(p
            .detail
            .unwrap()
            .contains("didn't all have the same changes"));
        assert!(p.steam_fix.is_none());
        assert_eq!(fix_short(SEVERAL), "several changes");
    }

    /// SHRED A BILLION (bug report Nov 28): crashed at 8–9 s; then Direct3D 12, GE-Proton, a fresh
    /// shader cache and NVIDIA raw access chains off went on and off over several starts. Only
    /// Direct3D 12 (CachyPlay's at first, then -dx12 typed in Steam) was in every start since.
    #[test]
    fn credit_goes_to_what_every_clean_start_shared() {
        let mut ev = Evidence {
            app_id: "1".into(),
            game_name: "SHRED A BILLION".into(),
            ..Default::default()
        };
        let mut run = |at: &str, secs: i64, tool: &str, fixes: &[&str], args: &[&str]| {
            let mut s = session(at, 0);
            s.end = Some(t(at) + crate::clock::secs(secs));
            s.tool = Some(tool.into());
            s.args = args.iter().map(|a| a.to_string()).collect();
            ev.sessions.push(s);
            let mut applied: Vec<String> = fixes.iter().map(|f| format!("Fix: {f}")).collect();
            applied.push("Use the graphics card".into());
            ev.launches.push(crate::wrapper::LaunchRecord {
                app_id: "1".into(),
                started_at: format!("{}-08:00", t(at).strftime("%Y-%m-%dT%H:%M:%S")),
                runtime_secs: secs as f64,
                applied,
                ..Default::default()
            });
        };
        run("2026-11-25 21:04:10", 8, "proton_experimental", &[], &[]);
        run("2026-11-25 21:06:03", 9, "proton-cachyos-slr", &[], &[]);
        run(
            "2026-11-25 21:07:36",
            39,
            "proton-cachyos-slr",
            &["Start in Direct3D 12"],
            &[],
        );
        run(
            "2026-11-25 21:22:34",
            30,
            "GE-Proton11-11-x86_64",
            &["Start in Direct3D 12", "Fresh shader cache"],
            &[],
        );
        run(
            "2026-11-25 21:32:03",
            180,
            "GE-Proton11-11-x86_64",
            &["Fresh shader cache", "NVIDIA raw access chains off"],
            &["-dx12"],
        );
        run(
            "2026-11-26 08:10:21",
            17_762,
            "GE-Proton11-11-x86_64",
            &["Fresh shader cache", "NVIDIA raw access chains off"],
            &["-dx12"],
        );
        for (at, x) in [("2026-11-25 21:04:18", 109), ("2026-11-25 21:06:12", 109)] {
            let mut c = crash(at);
            c.faults[0].xid = Some(x);
            ev.events.push(c);
        }
        ev.fixes.fixes = ["Fresh shader cache", "NVIDIA raw access chains off"]
            .iter()
            .enumerate()
            .map(|(i, l)| crate::fixes::Fix {
                id: format!("f{i}"),
                label: l.to_string(),
                env: [("X".to_string(), "1".to_string())].into_iter().collect(),
                args: vec![],
                applied_at: if i == 0 {
                    "2026-11-25T21:08:27-08:00"
                } else {
                    "2026-11-25T21:31:04-08:00"
                }
                .into(),
                temporary: false,
                verdict: None,
            })
            .collect();
        ev.switched_tool = Some("GE-Proton11-11-x86_64".into());
        ev.switched_at = Some(t("2026-11-25 21:09:39"));
        let p = progress(&ev, t("2026-11-28 17:00:00"));
        assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
        assert_eq!(p.headline, "Seems to work: Start in Direct3D 12");
        assert_eq!(p.steam_fix.as_deref(), Some("-dx12"));
        // Without the 21:07 start, Direct3D 12, the cache and the NVIDIA switch can't be told apart.
        ev.sessions.retain(|s| s.start != t("2026-11-25 21:07:36"));
        let p = progress(&ev, t("2026-11-28 17:00:00"));
        assert!(p.headline.contains(" or "), "{p:?}");
        assert!(p.detail.unwrap().contains("can't tell which one helped"));
        // If CachyPlay's Direct3D 12 gave a black screen, that rules out its version, not -dx12:
        // CachyPlay then can't tell -dx12 from the NVIDIA switch, and says so.
        ev.notes.notes.insert(
            "2026-11-25T21:22:34".into(),
            crate::notes::RunNote {
                kind: "black_screen".into(),
                online: None,
            },
        );
        let p = progress(&ev, t("2026-11-28 17:00:00"));
        assert_eq!(
            p.fix_label.as_deref(),
            Some("NVIDIA raw access chains off or Start in Direct3D 12"),
            "{p:?}"
        );
    }

    #[test]
    fn a_game_that_never_crashed_is_just_playing() {
        let mut ev = Evidence {
            app_id: "1".into(),
            ..Default::default()
        };
        ev.sessions.push(session("2026-11-24 20:00:00", 60));
        let mut s = session("2026-11-26 11:40:00", 0);
        s.end = None;
        ev.sessions.push(s);
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::RunsFine, "{p:?}");
        assert_eq!(p.light, Light::Green);
        assert_eq!(p.headline, "Playing now");
        assert!(p.playing_secs.is_some());
    }

    #[test]
    fn same_option_spellings() {
        assert!(same_option("-force-d3d12", "-dx12"));
        assert!(same_option("-force-d3d12", "-force-d3d12"));
        assert!(!same_option("-force-d3d12", "-dx11"));
        assert!(!same_option("-force-vulkan", "-dx12"));
    }

    #[test]
    fn two_runs_adding_up_to_an_hour_are_enough() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.sessions.push(session("2026-11-25 20:00:00", 40));
        ev.sessions.push(session("2026-11-25 21:00:00", 30));
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::WorksWithFix);
    }

    #[test]
    fn online_only_problems_count_only_online_runs() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.notes.online_only = true;
        ev.sessions.push(session("2026-11-25 20:00:00", 30));
        let p = progress(&ev, t(NOW));
        assert_eq!(p.stage, Stage::Testing);
        assert_eq!(p.ask_online.as_deref(), Some("2026-11-25T20:00:00"));
        ev.notes.notes.insert(
            "2026-11-25T20:00:00".into(),
            RunNote {
                kind: "fine".into(),
                online: Some(true),
            },
        );
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::SeemsToWork);
    }

    #[test]
    fn your_answer_wins() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.fixes.fixes[0].verdict = Some(false);
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::NotWorking);
        ev.fixes.fixes[0].verdict = Some(true);
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::WorksWithFix);
        // Saying "it stuttered" counts as a problem even without a driver crash.
        ev.fixes.fixes[0].verdict = None;
        ev.sessions.push(session("2026-11-25 20:00:00", 30));
        ev.notes.notes.insert(
            "2026-11-25T20:00:00".into(),
            RunNote {
                kind: "stutter".into(),
                online: None,
            },
        );
        assert_eq!(progress(&ev, t(NOW)).stage, Stage::NotWorking);
    }

    #[test]
    fn crashes_followed_by_clean_play_are_not_red() {
        let mut ev = halo();
        ev.sessions.push(session("2026-11-25 20:00:00", 40));
        let p = progress(&ev, t(NOW));
        assert_eq!((p.stage, p.light), (Stage::RunsFine, Light::Green));
    }

    #[test]
    fn timeline_reads_like_a_story() {
        let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
        ev.sessions.push(session("2026-11-25 20:00:00", 25));
        ev.sessions.push(Session {
            end: Some(t("2026-11-25 21:00:00")),
            ..session("2026-11-25 21:00:00", 0)
        });
        let items = timeline(&ev, t(NOW), 10);
        let texts: Vec<String> = items
            .iter()
            .map(|i| match i {
                Item::Run(r) => format!("{} | {}", r.text, r.counts.clone().unwrap_or_default()),
                Item::Event { text, .. } => format!("-- {text}"),
            })
            .collect();
        assert_eq!(
            texts[0],
            "Didn't start (closed after 0 s) | too short to count (needs 18 min)"
        );
        assert_eq!(texts[1], "Ran fine · 25 min | ✓ clean run 1 of 3");
        assert_eq!(texts[2], "-- Turned on: Start in Direct3D 12");
        assert_eq!(texts[3], "Graphics crash after 9 min | ");
        assert_eq!(
            timeline(&ev, t(NOW), 2)
                .iter()
                .filter(|i| matches!(i, Item::Run(_)))
                .count(),
            2
        );
    }
}
