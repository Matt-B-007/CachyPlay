// SPDX-License-Identifier: GPL-3.0-or-later
//! "Check this game": everything CachyPlay can find out about one game, read fresh with one
//! button. It says what it looked at, asks the player only what no log can tell, gives one
//! answer, and names what's missing. Nothing about the game or the PC is changed.

use crate::advice::{Confidence, Evidence, Status, Suggestion, Summary};
use crate::clock::DateTime;
use crate::history::Outcome;
use crate::manage::Ctx;
use crate::steam::Game;
use serde::Serialize;

/// One thing CachyPlay looked at.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Looked {
    pub what: &'static str,
    /// "ok" (looked, nothing wrong), "found" (looked, and it points at something) or "missing".
    pub state: &'static str,
    pub detail: String,
    /// Where in the window to do something about it: "fixes", "history", "setup" or "pc".
    pub place: Option<&'static str>,
}

/// The newest start, when nobody said how it went.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AskStart {
    /// Its key in the run notes.
    pub start: String,
    /// "Today, 9:37 PM, 14 min"
    pub when: String,
    /// How it ended isn't known.
    pub ended: bool,
    /// Whether it was online isn't known.
    pub online: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Checkup {
    pub what: String,
    pub why: Option<String>,
    pub next: String,
    /// "It works on Proton 10.0-4 by itself, so nothing needs adding."
    pub by_itself: Option<String>,
    /// "Likely", "Possible", "Long shot", or "" with no problem to explain (or a fix being tested).
    pub sure: &'static str,
    /// Something's wrong with the game.
    pub trouble: bool,
    pub fix_id: Option<String>,
    pub fix_label: Option<String>,
    pub looked: Vec<Looked>,
    pub ask: Option<AskStart>,
    /// The game's own settings aren't written down.
    pub ask_settings: bool,
    /// The one-start detailed log would add something: the suggestion's id.
    pub capture: Option<String>,
}

const CHANGES: &str = "Changes since the last start";

fn looked(what: &'static str, state: &'static str, detail: impl Into<String>) -> Looked {
    Looked {
        what,
        state,
        detail: detail.into(),
        place: match (what, state) {
            ("Graphics driver errors" | "Heat, power and memory" | CHANGES, "found") => {
                Some("history")
            }
            ("Proton's detailed log", "found") => Some("fixes"),
            ("This PC", "found") => Some("pc"),
            ("In-game settings", "missing") => Some("setup"),
            _ => None,
        },
    }
}

/// Read everything again, and say what it shows. `pc_problems`: titles from the PC check.
pub fn run(ctx: &Ctx, game: &Game, pc_problems: &[String]) -> Checkup {
    let logs = crate::evidence::kernel_logs_now();
    // Kept past two restarts, as after every start.
    crate::evidence::keep_crash_history(&ctx.paths, &logs);
    crate::protonbuilds::record(
        &ctx.paths,
        &crate::compat::installed(&ctx.steam.root, &ctx.steam.library_folders()),
    );
    let ev = crate::advice::gather(ctx, game, &logs);
    let suggestions = crate::advice::suggest(&ev);
    let summary = crate::advice::summary(&ev, &suggestions);
    look(
        &ev,
        &suggestions,
        &summary,
        &crate::advice::set_to(ctx, &ev),
        logs.this_boot.is_some(),
        pc_problems,
    )
}

fn look(
    ev: &Evidence,
    suggestions: &[Suggestion],
    summary: &Summary,
    set_to: &str,
    log_readable: bool,
    pc_problems: &[String],
) -> Checkup {
    let crashes: Vec<_> = ev.events.iter().collect();
    let runs = ev.runs(&crashes);
    let last = runs.iter().rfind(|r| r.session.end.is_some());
    let recent = |t: DateTime| crate::clock::between(t, ev.now()) < crate::clock::days(30);
    let trouble = runs
        .iter()
        .rev()
        .take(10)
        .any(|r| r.outcome == Outcome::Crashed && recent(r.session.start))
        || matches!(summary.light, crate::advice::Light::Red);
    let mut out = Vec::new();

    // Starts.
    out.push(match last {
        Some(r) => looked(
            "Starts",
            "ok",
            format!(
                "{} in Steam's log, the newest {}.",
                if runs.len() == 1 {
                    "1 start".to_string()
                } else {
                    format!("{} starts", runs.len())
                },
                crate::clock::short(r.session.start)
            ),
        ),
        None => looked(
            "Starts",
            "missing",
            "It hasn't been played since Steam's log begins. Play it once, then check again.",
        ),
    });
    // The driver's errors.
    let mine: Vec<DateTime> = ev
        .game_events_seen()
        .iter()
        .map(|e| e.at)
        .filter(|t| recent(*t))
        .collect();
    out.push(match mine.iter().max() {
        Some(newest) => looked(
            "Graphics driver errors",
            "found",
            format!(
                "{} in the last 30 days, the newest {}.",
                if mine.len() == 1 {
                    "1 crash".to_string()
                } else {
                    format!("{} crashes", mine.len())
                },
                crate::clock::short(*newest)
            ),
        ),
        None if log_readable => looked(
            "Graphics driver errors",
            "ok",
            "None in this game in the last 30 days.",
        ),
        None => looked(
            "Graphics driver errors",
            "missing",
            "The kernel's log can't be read on this account, so crashes may be missed.",
        ),
    });
    // Heat, power and memory during the newest start.
    let card = last.and_then(|r| {
        ev.cards
            .iter()
            .find(|(at, _)| crate::clock::between(*at, r.session.start).as_secs().abs() < 90)
    });
    out.push(match card {
        Some((_, v)) => looked("Heat, power and memory", if v.fine { "ok" } else { "found" }, v.text.clone()),
        None => looked("Heat, power and memory", "missing", "Not recorded in the last start. CachyPlay records the next one while its window or tray icon is open."),
    });
    // The Proton.
    out.push(looked(
        "Proton",
        "ok",
        match crate::advice::last_ran(ev) {
            _ if ev.native_linux.is_some() => {
                "It runs its Linux version, without Proton.".to_string()
            }
            Some(l) if l != set_to => format!("Set to {set_to}; the last start ran on {l}."),
            _ => format!("Set to {set_to}."),
        },
    ));
    // What changed.
    if let Some(r) = last {
        let changed = crate::progress::changed_between(ev, r.session.start, None);
        out.push(looked(
            CHANGES,
            if changed.len() > 1 { "found" } else { "ok" },
            if changed.is_empty() {
                "None.".to_string()
            } else {
                format!("{}.", changed.join("; "))
            },
        ));
    }
    // The game's own logs.
    if ev.uses_proton {
        let current = ev
            .proton_log_written
            .zip(last)
            .is_some_and(|(w, r)| w >= r.session.start);
        out.push(if current {
            looked(
                "Proton's detailed log",
                if ev.log_findings.is_empty() {
                    "ok"
                } else {
                    "found"
                },
                if ev.log_findings.is_empty() {
                    "Read: none of the known problems in it.".to_string()
                } else {
                    "Read: it shows a known problem.".to_string()
                },
            )
        } else {
            looked(
                "Proton's detailed log",
                if trouble { "missing" } else { "ok" },
                "None from the last start (it's only written when asked for).",
            )
        });
    }
    // The PC.
    out.push(if pc_problems.is_empty() {
        looked("This PC", "ok", "The PC check found no problems.")
    } else {
        looked("This PC", "found", format!("{}.", pc_problems.join("; ")))
    });
    // The game's own settings.
    let settings = ev.notes.in_game.last().filter(|g| !g.text.is_empty());
    out.push(match settings {
        Some(g) => looked("In-game settings", "ok", format!("You wrote: {}.", g.text)),
        None => looked(
            "In-game settings",
            "missing",
            "CachyPlay can't read them; only you can say.",
        ),
    });

    let ask = last.filter(|r| recent(r.session.start)).and_then(|r| {
        let note = ev.notes.get(r.session.start);
        // The driver's own error already says how it ended.
        let ended = !(r.outcome == Outcome::Crashed) && note.is_none_or(|n| n.kind.is_empty());
        let online = trouble && note.is_none_or(|n| n.online.is_none());
        (ended || online).then(|| AskStart {
            start: crate::notes::key(r.session.start),
            when: format!(
                "{}, {}",
                crate::clock::short(r.session.start),
                crate::history::duration_text(r.session.duration().unwrap_or_default())
            ),
            ended,
            online,
        })
    });
    let open = |s: &&Suggestion| s.status == Status::New && !s.heads_up;
    let lead = suggestions
        .iter()
        .find(|s| summary.fix_id.as_deref() == Some(s.id.as_str()))
        .or_else(|| suggestions.iter().find(open));
    // Only for a problem with a suggestion behind it: while a fix is being tested there's none.
    let broken = matches!(summary.light, crate::advice::Light::Red);
    let sure = match lead.filter(|_| broken).map(|s| s.confidence) {
        Some(Confidence::Likely) => "Likely",
        Some(Confidence::Possible) => "Possible",
        Some(Confidence::Unsure) => "Long shot",
        None => "",
    };
    let next = match (&summary.todo, lead) {
        (Some(t), _) => t.clone(),
        (None, Some(s)) if trouble => s.title.clone(),
        _ if last.is_none() => "Play it once, then check again.".into(),
        _ => "Nothing to do.".into(),
    };
    Checkup {
        what: summary.what.clone(),
        why: summary.why.clone(),
        next,
        by_itself: crate::advice::works_by_itself(ev).map(|b| b.line()),
        sure,
        trouble,
        fix_id: summary.fix_id.clone(),
        fix_label: summary.fix_label.clone(),
        looked: out,
        ask,
        ask_settings: trouble && settings.is_none(),
        capture: suggestions
            .iter()
            .find(|s| s.id == "capture_proton_log" && s.status == Status::New)
            .map(|s| s.id.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crashmatch::{CrashEvent, GpuFault, Session};
    use crate::notes::{InGame, RunNote};

    fn t(h: u32, m: u32) -> DateTime {
        crate::clock::at(2026, 12, 27, h, m, 0)
    }

    fn check(ev: &Evidence) -> Checkup {
        let s = crate::advice::suggest(ev);
        let sum = crate::advice::summary(ev, &s);
        look(ev, &s, &sum, "Proton 10.0-4", true, &[])
    }

    fn state<'a>(c: &'a Checkup, what: &str) -> &'a str {
        c.looked.iter().find(|l| l.what == what).unwrap().state
    }

    fn halo() -> Evidence {
        let run = |h, m, mins, tool: &str| Session {
            app_id: "1240440".into(),
            start: t(h, m),
            end: Some(t(h, m) + crate::clock::mins(mins)),
            source: "Steam",
            through: String::new(),
            tool: Some(tool.into()),
            settings: vec![],
            args: vec![],
        };
        let at = t(9, 14) - crate::clock::secs(5);
        Evidence {
            app_id: "1240440".into(),
            game_name: "Halo Infinite".into(),
            uses_proton: true,
            now: Some(t(12, 0)),
            nvidia_driver: Some("620.85.02".into()),
            sessions: vec![
                run(9, 0, 14, "GE-Proton11-11"),
                run(10, 0, 45, "Proton 10.0"),
            ],
            events: vec![CrashEvent {
                at,
                app_id: Some("1240440".into()),
                faults: vec![GpuFault {
                    at,
                    xid: Some(109),
                    ..Default::default()
                }],
            }],
            ..Default::default()
        }
    }

    #[test]
    fn says_what_it_looked_at_and_asks_only_what_it_cant_see() {
        let mut ev = halo();
        let c = check(&ev);
        assert!(c.trouble);
        assert_eq!(state(&c, "Graphics driver errors"), "found");
        assert_eq!(state(&c, "Heat, power and memory"), "missing");
        assert_eq!(state(&c, "In-game settings"), "missing");
        assert_eq!(state(&c, "This PC"), "ok");
        let ask = c.ask.expect("the last start wasn't answered for");
        assert!(
            ask.ended && ask.online && ask.when.contains("45 min"),
            "{ask:?}"
        );
        assert!(c.ask_settings);
        // Answered and recorded: nothing left to ask.
        ev.notes.notes.insert(
            ask.start,
            RunNote {
                kind: "fine".into(),
                online: Some(true),
                ..Default::default()
            },
        );
        ev.notes.in_game = vec![InGame {
            at: "2026-12-27T08:00:00".into(),
            text: "async compute off".into(),
        }];
        ev.cards = vec![(
            t(10, 0),
            crate::gpulog::Verdict {
                fine: true,
                text: "Heat, power and memory look fine (at most 71 °C).".into(),
            },
        )];
        let c = check(&ev);
        assert!(c.ask.is_none() && !c.ask_settings);
        assert_eq!(state(&c, "Heat, power and memory"), "ok");
    }

    #[test]
    fn a_driver_crash_isnt_asked_about_again_and_a_quiet_game_isnt_bothered() {
        let mut ev = halo();
        ev.sessions.pop();
        let c = check(&ev);
        let ask = c.ask.expect("only whether it was online");
        assert!(!ask.ended && ask.online);
        assert!(!c.sure.is_empty() && c.next != "Nothing to do.");
        // Never any trouble: how it ended is the only question.
        ev.events.clear();
        let c = check(&ev);
        assert!(!c.trouble && c.sure.is_empty() && !c.ask_settings);
        assert!(c.ask.is_some_and(|a| a.ended && !a.online));
        // Never played.
        ev.sessions.clear();
        let c = check(&ev);
        assert_eq!(state(&c, "Starts"), "missing");
        assert!(c.ask.is_none());
        assert_eq!(c.next, "Play it once, then check again.");
    }

    #[test]
    fn says_when_the_proton_is_all_it_takes() {
        let mut ev = halo();
        assert_eq!(check(&ev).by_itself, None);
        ev.events.clear();
        ev.sessions.remove(0);
        ev.sessions[0].end = Some(t(11, 10));
        let c = check(&ev);
        assert!(c
            .by_itself
            .unwrap()
            .starts_with("It works on Proton 10.0 by itself"));
    }

    #[test]
    fn everything_it_points_at_says_where_to_go() {
        for what in [
            "Graphics driver errors",
            "Heat, power and memory",
            CHANGES,
            "Proton's detailed log",
            "This PC",
        ] {
            assert!(looked(what, "found", "").place.is_some(), "{what}");
            assert_eq!(looked(what, "ok", "").place, None, "{what}");
        }
        // Every "found" line of a real check has one.
        let c = check(&halo());
        assert!(c.looked.iter().any(|l| l.state == "found"));
        assert!(c
            .looked
            .iter()
            .all(|l| l.state != "found" || l.place.is_some()));
    }
}
