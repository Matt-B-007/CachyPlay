// SPDX-License-Identifier: GPL-3.0-or-later
//! Where a game stands, step by step, and the timeline behind it.
//!
//! Status steps after a change (a fix, your own settings, or a Proton switch):
//!   Testing a fix (0, 1 or 2 clean runs; the stage is still called SeemsToWork after the first,
//!   but the words are the same) → Works with a fix (3 clean runs, or 2 adding up to an hour). Any graphics crash after the change → Not working again.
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

mod credit;
#[cfg(test)]
mod tests;
mod timeline;

pub use credit::*;
pub use timeline::*;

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
    /// Why a clean run is that long, for "Why 18 min?".
    pub needed_why: String,
    /// What goes wrong and when: "crashes after 7–10 min". The start of a bug report's summary.
    pub trouble: Option<String>,
    /// It worked, then a graphics driver update came and it has crashed since: "Dec 2
    /// (620.73.04 → 620.85.02)". Shown as "Stopped working after a driver update".
    pub broke_after: Option<String>,
    /// Started at least once, as far as Steam's log or its own record knows.
    pub played: bool,
    /// The last start from Steam's own record, when its log doesn't reach back that far.
    pub last_played: Option<i64>,
    /// A Proton version chosen in Steam after the crashes, being tested as the fix.
    pub steam_tool: Option<String>,
    pub clean_runs: usize,
    pub clean_secs: i64,
    pub playing_secs: Option<i64>,
    /// A short start right after a change that the player hasn't described yet: the window asks
    /// "What happened?" about it.
    pub ask: Option<AskStart>,
    /// Worth a question the moment the game closes (`ask` is about that start): a fix is being
    /// tested, or it had trouble lately and hasn't run well three times since. A game that works
    /// isn't asked about after every start.
    #[serde(skip)]
    pub ask_on_close: bool,
    /// The start going on now uses the fix being tested, so it can count once it ends.
    pub playing_counts: bool,
    pub online_only: bool,
    /// Start time of the newest ended start that needs "Was that online?" answered.
    pub ask_online: Option<String>,
    /// Set when the fix is something typed into Steam's own launch options (like `-dx12`) that
    /// CachyPlay never applied: the options, as typed.
    pub steam_fix: Option<String>,
}

impl Progress {
    /// A change is on and hasn't shown yet whether it helps.
    pub fn testing_a_change(&self) -> bool {
        self.fix_label.is_some() && matches!(self.stage, Stage::Testing | Stage::SeemsToWork)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RunRow {
    /// Start time as "2026-11-25T19:20:06" (the key for notes).
    pub start: String,
    pub secs: Option<i64>,
    pub running: bool,
    /// "crash", "fine", "short", "running", "ok", "problem", or "unsure" (it ended
    /// without a graphics crash, in a game whose picture has frozen lately, and nobody said how)
    pub outcome: &'static str,
    /// The game's own options in Steam's launch line for this start (settings and `-flags`).
    pub steam_options: Vec<String>,
    /// "Graphics crash after 4 min", "Ran fine · 45 min", "Closed after 12 s"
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
    /// The kernel this start ran on (CachyPlay starts only).
    pub kernel: Option<String>,
    /// Heat, power and memory during this start, in plain words, when they were recorded.
    pub card: Option<String>,
    /// The game's own settings then, as the player wrote them.
    pub in_game: Option<String>,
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

/// The player said the picture froze in a recent start. A freeze can leave nothing in any log, so
/// from then on a start only counts as clean once the player says it ran fine.
fn froze_lately(ev: &Evidence, now: DateTime) -> bool {
    let since = now - crate::clock::days(LOOKBACK_DAYS);
    ev.notes.notes.iter().any(|(start, n)| {
        n.kind == "froze"
            && crate::clock::parse(start, "%Y-%m-%dT%H:%M:%S").is_some_and(|at| at > since)
    })
}

/// A start nobody can vouch for, in a game that freezes: no graphics crash and no answer.
fn needs_answer(s: &Start, froze: bool) -> bool {
    froze && !s.bad() && s.note.is_none_or(|n| n.kind.is_empty())
}

fn starts<'a>(ev: &'a Evidence) -> Vec<Start<'a>> {
    let crashes: Vec<_> = ev.events.iter().collect();
    ev.runs(&crashes)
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
            && crate::engine::joined(&fix.args).iter().all(|a| {
                s.args
                    .iter()
                    .any(|x| crate::engine::same_option(ev.engine, a, x))
            })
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
    crate::engine::same_option(crate::engine::Engine::Unknown, a, b)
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
        .filter(|f| !f.temporary && !crate::fixes::for_performance(&f.id))
        .filter(|f| !f.env.is_empty() || !f.args.is_empty())
        .collect()
}

/// A plain name for something typed into Steam's launch options: `-dx12` is "Start in Direct3D 12".
pub fn option_name(opt: &str) -> String {
    for (probe, name) in [
        ("-force-d3d12", "Start in Direct3D 12"),
        ("-force-d3d11", "Start in Direct3D 11"),
        ("-force-vulkan", "Start in Vulkan"),
        ("-force-glcore", "Start in OpenGL"),
    ] {
        if same_option(probe, opt) {
            return name.into();
        }
    }
    opt.to_string()
}

/// Launch options a start had that an earlier (bad) start didn't.
fn new_options(engine: crate::engine::Engine, now: &Session, before: &Session) -> Vec<String> {
    let args = now
        .args
        .iter()
        .filter(|a| crate::engine::reads(engine, a))
        .filter(|a| {
            !before
                .args
                .iter()
                .any(|b| crate::engine::same_option(engine, a, b))
        });
    let settings = now.settings.iter().filter(|x| !before.settings.contains(x));
    args.chain(settings).cloned().collect()
}

fn has_options(engine: crate::engine::Engine, s: &Session, opts: &[String]) -> bool {
    opts.iter().all(|o| {
        s.args
            .iter()
            .any(|a| crate::engine::same_option(engine, a, o))
            || s.settings.contains(o)
    })
}

pub fn mins_text(secs: i64) -> String {
    mins(secs)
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
        .filter(|f| !f.temporary && !crate::fixes::for_performance(&f.id))
        .filter_map(|f| Some((f.label.clone(), parse(&f.applied_at)?)))
        .max_by_key(|x| x.1);
    if let (Some(tool), Some(at)) = (&ev.switched_tool, ev.switched_at) {
        if best.as_ref().is_none_or(|b| at > b.1) {
            best = Some((format!("Switch to {}", crate::compat::friendly(tool)), at));
        }
    }
    best
}

/// A start to ask "What happened?" about.
#[derive(Debug, Clone, Serialize)]
pub struct AskStart {
    /// The start's key in the run notes ("2026-11-25T19:20:06").
    pub start: String,
    /// When it started, for people: "Today, 9:37 PM".
    pub when: String,
    pub secs: i64,
    /// The change it came right after: "Start in Direct3D 12". Empty for a longer start.
    pub after: String,
    /// It ran 3 minutes or more, with no graphics crash: only the player knows how it ended.
    pub long: bool,
}

/// The newest short start (under a minute) since the newest change, from the last week, with no
/// answer yet and nothing that ran properly between the change and it. Its answer decides whether
/// it counts against the change. Without one, the newest start of 3 minutes or more in a game with
/// recent trouble: a frozen picture or a crash of the game itself leaves nothing in the driver's
/// log.
fn ask_about(
    all: &[Start],
    changed: Option<&(String, DateTime)>,
    trouble: bool,
    now: DateTime,
) -> Option<AskStart> {
    if let Some(short) = ask_about_short(all, changed, now) {
        return Some(short);
    }
    let s = all.last()?;
    let recent = crate::clock::between(s.session.start, now) < crate::clock::hours(24 * 2);
    let secs = s.secs()?;
    let unknown = matches!(s.outcome, Outcome::Played | Outcome::Ok)
        && s.note.is_none_or(|n| n.kind.is_empty());
    (trouble && recent && unknown && secs >= history::SHORT).then(|| AskStart {
        start: crate::notes::key(s.session.start),
        when: crate::clock::short(s.session.start),
        secs,
        after: String::new(),
        long: true,
    })
}

fn ask_about_short(
    all: &[Start],
    changed: Option<&(String, DateTime)>,
    now: DateTime,
) -> Option<AskStart> {
    let (label, at) = changed?;
    let since: Vec<&Start> = all.iter().filter(|s| s.session.start >= *at).collect();
    let s = since.iter().rev().find(|s| s.outcome == Outcome::Short)?;
    let ran_before = since.iter().any(|x| {
        x.session.start < s.session.start && matches!(x.outcome, Outcome::Played | Outcome::Ok)
    });
    let recent = crate::clock::between(s.session.start, now) < crate::clock::hours(24 * 7);
    (s.note.is_none() && !ran_before && recent).then(|| AskStart {
        start: crate::notes::key(s.session.start),
        when: crate::clock::short(s.session.start),
        secs: s.secs().unwrap_or(0),
        after: label.clone(),
        long: false,
    })
}

/// What changed between a start and the next one (or now), one line per kind of thing: the
/// graphics driver, the kernel, the Proton, CachyPlay's fixes, the game, and what the player wrote
/// down. Two or more, and nobody can say which made the difference.
pub fn changed_between(ev: &Evidence, from: DateTime, to: Option<DateTime>) -> Vec<String> {
    let within = |t: DateTime| t > from && to.is_none_or(|x| t < x);
    let mut out: Vec<String> = Vec::new();
    let mut updated = |label: &str, is: &dyn Fn(&str) -> bool| {
        let mine: Vec<_> = ev
            .driver_updates
            .iter()
            .filter(|u| within(u.at) && is(&u.package))
            .collect();
        if let (Some(a), Some(b)) = (mine.first(), mine.last()) {
            out.push(format!("{label} {} → {}", a.from, b.to));
        }
    };
    // One package stands for the driver: its parts are updated together.
    updated("NVIDIA driver", &|p| p == "nvidia-utils");
    updated("Mesa", &|p| p == "mesa");
    updated("kernel", &|p| {
        p == "linux-cachyos" || p == "linux-cachyos-lts"
    });
    // The Proton: another one, or the same folder with another build.
    let mine = || ev.sessions.iter().filter(|s| s.app_id == ev.app_id);
    let at = |t: DateTime| mine().find(|s| s.start == t).and_then(|s| s.tool.clone());
    let before = at(from).map(|t| ev.builds.exact(&t, from));
    let after = match to {
        Some(t) => at(t).map(|x| ev.builds.exact(&x, t)),
        // Not started since: the Proton it's set to now.
        None => ev
            .forced_tool
            .as_deref()
            .map(|t| ev.builds.exact(t, ev.now())),
    };
    if let (Some(a), Some(b)) = (before, after) {
        if a != b {
            out.push(format!("{a} → {b}"));
        }
    }
    let mut fixes: Vec<String> = Vec::new();
    for t in ev
        .tries
        .tries
        .iter()
        .filter(|t| !t.id.starts_with("proton:"))
    {
        if t.on().is_some_and(within) && t.off().is_none_or(|off| !within(off)) {
            fixes.push(format!("{} on", t.label));
        } else if t.off().is_some_and(within) && t.on().is_none_or(|on| !within(on)) {
            fixes.push(format!("{} off", t.label));
        }
    }
    out.extend(fixes);
    if ev.game_updated.is_some_and(within) {
        out.push("the game was updated".into());
    }
    let wrote = |at: &str| at.parse::<DateTime>().is_ok_and(within);
    out.extend(
        ev.notes
            .my_changes
            .iter()
            .filter(|c| wrote(&c.at))
            .map(|c| c.text.clone()),
    );
    // Writing the settings down for the first time isn't a change.
    for pair in ev.notes.in_game.windows(2) {
        if wrote(&pair[1].at) && !pair[0].text.is_empty() && !pair[1].text.is_empty() {
            out.push(format!("in-game settings: {}", pair[1].text));
        }
    }
    out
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
        .filter(|f| !f.temporary && !crate::fixes::for_performance(&f.id))
        .filter_map(|f| Some((parse(&f.applied_at)?, f.label.clone())))
        .filter(|(t, _)| after(*t))
        .collect();
    if let (Some(tool), Some(at)) = (&ev.switched_tool, ev.switched_at) {
        if after(at) {
            v.push((at, format!("Switch to {}", crate::compat::friendly(tool))));
        }
    }
    // A Proton changed in Steam (or by CachyPlay's tool) between the start before the change and
    // the one after it is a change too, even with no record of CachyPlay making it.
    let mine = || ev.sessions.iter().filter(|s| s.app_id == ev.app_id);
    let before = mine().filter(|s| s.start < newest).max_by_key(|s| s.start);
    let next = mine().filter(|s| s.start > newest).min_by_key(|s| s.start);
    if let (Some(a), Some(b)) = (
        before.and_then(|s| s.tool.as_deref()),
        next.and_then(|s| s.tool.as_deref()),
    ) {
        let name = format!("Switch to {}", crate::compat::friendly(b));
        if !crate::advice::same_tool(a, b) && !v.iter().any(|x| x.1 == name) {
            v.push((newest, name));
        }
    }
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

/// Steam's record of play time decides a game played before its log: this long in all counts as
/// having run fine; less is a quick look.
pub const PLAYED_ENOUGH_MINUTES: u64 = 15;

pub fn progress(ev: &Evidence, now: DateTime) -> Progress {
    let mut p = where_it_stands(ev, now);
    let all = starts(ev);
    // While a change is being tested its longer starts are asked about too, crash or no crash
    // before it: only the player can say whether it helped.
    if p.ask.is_none() && p.testing_a_change() {
        p.ask = ask_about(&all, None, true, now).filter(|a| {
            p.changed_at
                .is_some_and(|at| crate::notes::key(at).as_str() < a.start.as_str())
        });
    }
    p.ask_on_close = p.ask.is_some()
        && match p.stage {
            Stage::Testing | Stage::SeemsToWork | Stage::NotWorking | Stage::Unknown => true,
            Stage::WorksWithFix => false,
            Stage::RunsFine => {
                let well = all
                    .iter()
                    .rev()
                    .take_while(|s| !s.bad())
                    .filter(|s| s.secs().is_some_and(|x| x >= history::SHORT))
                    .count();
                well <= RUNS_FOR_WORKS
            }
        };
    p
}

fn where_it_stands(ev: &Evidence, now: DateTime) -> Progress {
    let all = starts(ev);
    let (needed, range) = clean_length(ev, now);
    let needed_text = match range {
        Some((lo, hi)) if lo == hi => format!(
            "{} without a crash (it used to crash after {})",
            mins(needed),
            mins(hi)
        ),
        Some((lo, hi)) => format!(
            "{} without a crash (it used to crash within {})",
            mins(needed),
            history::range_text(lo, hi)
        ),
        None => format!("{} without a crash", mins(needed)),
    };
    let trouble = range.map(|(lo, hi)| {
        let newest = all.iter().rfind(|s| s.bad() || s.crash_after.is_some());
        let does = match newest.and_then(|s| s.note).map(|n| n.kind.as_str()) {
            Some("froze") => "freezes",
            Some("black_screen") => "shows a black screen",
            Some("stutter") => "stutters",
            Some("glitches") => "has graphics glitches",
            _ => "crashes",
        };
        format!("{does} after {}", history::range_text(lo, hi))
    });
    let needed_why = match range {
        None => format!(
            "There's no recent crash to compare with, so a clean run is {}.",
            mins(needed)
        ),
        Some((lo, hi)) => {
            let when = if lo == hi {
                format!("after {}", mins(hi))
            } else {
                format!("within {}", history::range_text(lo, hi))
            };
            let rule = if needed == MIN_CLEAN {
                format!("{} is the shortest run CachyPlay counts", mins(needed))
            } else if needed == MAX_CLEAN {
                "an hour is the longest CachyPlay asks for".to_string()
            } else {
                format!("{} is about twice the longest of those", mins(needed))
            };
            format!(
                "It used to crash {when}. {}, so a run that long without a crash shows the fix holds.",
                capitalise(&rule)
            )
        }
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
    let froze = froze_lately(ev, now);
    let clean: Vec<&&&Start> = ended_after
        .iter()
        .filter(|s| !needs_answer(s, froze))
        .filter(|s| !s.bad() && counts_mode(s) && s.secs().unwrap_or(0) >= needed)
        .collect();
    let clean_secs: i64 = ended_after
        .iter()
        .filter(|s| !needs_answer(s, froze))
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
    let ask = ask_about(&all, changed.as_ref(), range.is_some(), now);
    let mut p = Progress {
        ask,
        ask_on_close: false,
        stage: Stage::Unknown,
        light: Light::Grey,
        headline: String::new(),
        detail: None,
        fix_label: changed.as_ref().map(|c| c.0.clone()),
        changed_at: changed.as_ref().map(|c| c.1),
        needed_secs: needed,
        needed_text,
        needed_why,
        trouble,
        broke_after: None,
        played: false,
        last_played: None,
        steam_tool: None,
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
        let several = together.len() > 1;
        let shown = if several {
            format!(
                "{} changes at once ({})",
                together.len(),
                together.join(", ")
            )
        } else {
            label.clone()
        };
        // "Crashed again after "Fresh shader cache"", but "Crashed again after 2 changes at once
        // (…)" without quotes.
        let quoted = if several {
            shown.clone()
        } else {
            format!("\"{shown}\"")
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
                format!("Crashed again after {quoted}"),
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
                format!("Testing a fix: {label}"),
                Some(format!("Playing now, {} of {}.", mins(secs), mins(needed))),
            );
        } else if !clean.is_empty() || clean_secs >= needed {
            let left = RUNS_FOR_WORKS - clean.len().min(RUNS_FOR_WORKS);
            set(
                &mut p,
                Stage::SeemsToWork,
                Light::Yellow,
                format!("Testing a fix: {label}"),
                Some(format!(
                    "{} without a crash since {}. {} to be sure.",
                    mins(clean_secs),
                    day(*at),
                    history_count(left.max(1), "more clean run")
                )),
            );
        } else if !ended_after.is_empty() {
            set(
                &mut p,
                Stage::Testing,
                Light::Yellow,
                format!("Testing a fix: {label}"),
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
                format!("Testing a fix: {label}"),
                Some(msg),
            );
        }
        p.played = !all.is_empty();
        apply_credit(&mut p, credit.as_ref());
        driver_broke_it(&mut p, ev);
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
        let good = all.iter().rev().find(|s| qualifies(s));
        let opts = good
            .zip(bad_start)
            .map(|(good, bad)| new_options(ev.engine, good.session, bad.session))
            .unwrap_or_default();
        // A Proton version chosen in Steam after the crashes is a fix too.
        let tool_switch: Option<String> = good.zip(bad_start).and_then(|(g, b)| {
            g.session
                .tool
                .clone()
                .filter(|t| b.session.tool.as_ref() != Some(t))
        });
        let with_opts: Vec<&Start> = all
            .iter()
            .filter(|s| qualifies(s) && has_options(ev.engine, s.session, &opts))
            .filter(|s| tool_switch.is_none() || s.session.tool == tool_switch)
            .collect();
        // Which of them count: in a game that freezes, only the ones the player said ran fine.
        let counted: Vec<&&Start> = with_opts
            .iter()
            .filter(|s| !needs_answer(s, froze))
            .collect();
        if (!opts.is_empty() || tool_switch.is_some()) && !with_opts.is_empty() {
            let label = opts
                .iter()
                .map(|o| option_name(o))
                .chain(
                    tool_switch
                        .iter()
                        .map(|t| format!("Switch to {}", crate::compat::friendly(t))),
                )
                .collect::<Vec<_>>()
                .join(", ");
            let typed = opts.join(" ");
            // "with -dx12 in Steam's launch options", "on proton-cachyos-slr (chosen in Steam)"
            let how = match (&tool_switch, opts.is_empty()) {
                (Some(t), true) => format!("on {} (chosen in Steam)", crate::compat::friendly(t)),
                (Some(t), false) => format!(
                    "with {typed} in Steam's launch options on {}",
                    crate::compat::friendly(t)
                ),
                (None, _) => format!("with {typed} in Steam's launch options"),
            };
            let secs: i64 = counted.iter().filter_map(|s| s.secs()).sum();
            p.fix_label = Some(label.clone());
            p.steam_fix = (!typed.is_empty()).then(|| typed.clone());
            p.steam_tool = tool_switch.clone();
            p.changed_at = with_opts
                .first()
                .map(|s| s.session.start - crate::clock::secs(1));
            p.clean_runs = counted.len();
            p.clean_secs = secs;
            let n = history_count(counted.len(), "clean run");
            if counted.len() >= RUNS_FOR_WORKS || (counted.len() >= 2 && secs >= 3600) {
                set(
                    &mut p,
                    Stage::WorksWithFix,
                    Light::Green,
                    format!("Works with a fix: {label}"),
                    Some(format!("{n} {how} since the last problem on {}.", day(b))),
                );
            } else {
                set(
                    &mut p,
                    Stage::SeemsToWork,
                    Light::Yellow,
                    format!("Testing a fix: {label}"),
                    Some(format!(
                        "{n} {how} since the last problem on {}. {} to be sure.",
                        day(b),
                        history_count(
                            RUNS_FOR_WORKS.saturating_sub(counted.len()),
                            "more clean run"
                        )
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
    } else if let Some((last, minutes)) = ev
        .steam_play
        .and_then(|r| r.last_played.map(|t| (t, r.minutes)))
    {
        // Played before Steam's log reaches back: Steam's own record says when, and for how long.
        let day = crate::clock::from_unix(last)
            .map(|t| t.strftime("%b %-d, %Y").to_string())
            .unwrap_or_default();
        if minutes.is_none_or(|m| m >= PLAYED_ENOUGH_MINUTES) {
            // A lifetime total, so rounded: "70 hours", "1 hour", "40 min".
            let total = minutes
                .map(|m| match (m + 30) / 60 {
                    _ if m < 60 => format!(", {m} min in all"),
                    1 => ", 1 hour in all".to_string(),
                    h => format!(", {h} hours in all"),
                })
                .unwrap_or_default();
            set(
                &mut p,
                Stage::RunsFine,
                Light::Green,
                "Runs fine".into(),
                Some(format!(
                    "Last played {day}{total}, and CachyPlay hasn't seen it crash."
                )),
            );
        } else {
            set(
                &mut p,
                Stage::Unknown,
                Light::Grey,
                "Not enough play to tell".into(),
                Some(format!("Last played {day}, only briefly.")),
            );
        }
        p.last_played = Some(last);
    } else if ev.steam_play.is_some() {
        set(
            &mut p,
            Stage::Unknown,
            Light::Grey,
            "Not played yet".into(),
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
    p.played = !all.is_empty() || p.last_played.is_some();
    apply_credit(&mut p, credit.as_ref());
    driver_broke_it(&mut p, ev);
    if p.detail.is_none() {
        p.detail = started_before_on(ev);
    }
    p
}

/// CachyPlay is on, but every start Steam knows of came before it was: say so, and ask for one more
/// start, rather than leaving it to look as if a start through CachyPlay never ended.
pub fn started_before_on(ev: &Evidence) -> Option<String> {
    if !ev.cachyplay_on || !ev.launches.is_empty() {
        return None;
    }
    let last = ev
        .sessions
        .iter()
        .filter(|s| s.app_id == ev.app_id)
        .max_by_key(|s| s.start)?;
    let at = last.start.strftime("%b %-d, %H:%M");
    Some(if last.end.is_none() {
        format!(
            "It's running now, started at {at} before CachyPlay was on for it. When it closes, start it once more so CachyPlay can watch it."
        )
    } else {
        format!(
            "CachyPlay was turned on after the last start ({at}). Start the game once more so CachyPlay can watch it."
        )
    })
}

fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// It worked until a graphics driver update, and has crashed since: say that, not just "Not
/// working" or "Crashed again after" a fix that had been working.
fn driver_broke_it(p: &mut Progress, ev: &Evidence) {
    if p.stage != Stage::NotWorking {
        return;
    }
    let Some((s, u)) =
        crate::advice::streak(ev).and_then(|s| s.driver_change.clone().map(|u| (s, u)))
    else {
        return;
    };
    let base = |v: &str| {
        v.rsplit_once('-')
            .map_or(v.to_string(), |(a, _)| a.to_string())
    };
    let day = |t: DateTime| t.strftime("%b %-d").to_string();
    p.broke_after = Some(format!(
        "{} ({} → {})",
        day(u.at),
        base(&u.from),
        base(&u.to)
    ));
    p.headline = "Stopped working after a driver update".into();
    p.detail = Some(format!(
        "It ran fine until {}. The graphics driver updated on {} ({} → {}), and it has crashed since. Try another Proton version first; going back to the old driver comes after that.",
        day(s.last_good),
        day(u.at),
        base(&u.from),
        base(&u.to)
    ));
}
