// SPDX-License-Identifier: GPL-3.0-or-later
//! The game's starts, newest first, with fixes and updates where they happened.

use super::*;

pub(super) fn history_count(n: usize, what: &str) -> String {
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
    let froze = froze_lately(ev, now);
    let trouble = clean_length(ev, now).1.is_some();
    let changed_at = p.changed_at;
    let fixes = tested_fixes(ev, changed_at.is_some() && p.steam_fix.is_none());
    let mut clean_n = 0;
    let mut clean_secs = 0;
    let mut confirmed = false;
    let mut rows: Vec<(DateTime, Item)> = Vec::new();
    for s in &all {
        let st = s.session.start;
        let secs = s.secs();
        let launch = launch_for(ev, s.session);
        let (outcome, text) = match (s.outcome, secs, s.crash_after) {
            (Outcome::Crashed, _, Some(c)) => {
                ("crash", format!("Graphics crash after {}", mins(c)))
            }
            // The player's word for it: nothing came from the graphics driver.
            (Outcome::Crashed, x, None) => {
                let what = match s.note.map(|n| n.kind.as_str()) {
                    Some("froze") => "Picture froze",
                    Some("black_screen") => "Black screen",
                    Some("crash") => "Crashed to the desktop",
                    _ => "Graphics crash",
                };
                (
                    "crash",
                    match x {
                        Some(x) => format!("{what} · {}", mins(x)),
                        None => what.to_string(),
                    },
                )
            }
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
            (_, Some(x), _) if needs_answer(s, froze) => {
                ("unsure", format!("Ended after {}, cause unknown", mins(x)))
            }
            // In a game with recent crashes, only the player can say it ran fine.
            (_, Some(x), _) if trouble && s.note.is_none_or(|n| n.kind.is_empty()) => {
                ("fine", format!("No crash seen · {}", mins(x)))
            }
            (_, Some(x), _) => ("fine", format!("Ran fine · {}", mins(x))),
            _ => ("ok", "Ended, time not recorded".into()),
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
        } else if needs_answer(s, froze) && secs.unwrap_or(0) >= p.needed_secs {
            Some("did it run fine? answer to count it".into())
        } else if secs.unwrap_or(0) >= p.needed_secs
            && (!p.online_only || s.note.and_then(|n| n.online) == Some(true))
        {
            clean_n += 1;
            clean_secs += secs.unwrap_or(0);
            let text = clean_text(clean_n, clean_secs, &mut confirmed);
            Some(if used == FixUse::InSteam {
                format!("✓ {text} (CachyPlay off, fix in Steam: counts too)")
            } else {
                format!("✓ {text}")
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
                tool: s.session.tool.as_deref().map(|t| ev.builds.exact(t, st)),
                graphics: graphics_for(ev, s.session),
                applied: launch
                    .map(|l| {
                        l.applied
                            .iter()
                            .map(|a| crate::fixes::current_name(a))
                            .collect()
                    })
                    .unwrap_or_default(),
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
                kernel: launch.and_then(|l| l.kernel.clone()),
                card: ev
                    .cards
                    .iter()
                    .find(|(at, _)| crate::clock::between(*at, st).as_secs().abs() < 90)
                    .map(|(_, v)| v.text.clone()),
                in_game: ev.notes.in_game_at(st).map(str::to_string),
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
    // A start on a different Proton or kernel than the one before, that no change explains
    // (a Proton switch you made is listed already): say so, so nothing changes unseen.
    let mut by_time: Vec<&_> = all.iter().collect();
    by_time.sort_by_key(|s| s.session.start);
    for pair in by_time.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let switched_between = ev.tries.tries.iter().any(|t| {
            t.id.starts_with("proton:")
                && [t.on(), t.off()]
                    .into_iter()
                    .flatten()
                    .any(|x| x > a.session.start && x <= b.session.start)
        });
        if let (Some(ta), Some(tb)) = (&a.session.tool, &b.session.tool) {
            let (fa, fb) = (crate::compat::friendly(ta), crate::compat::friendly(tb));
            if fa != fb && !switched_between {
                events.push((
                    b.session.start - crate::clock::secs(1),
                    "proton",
                    format!("Ran on {fb} (the start before was on {fa})"),
                ));
            }
        }
        let ka = launch_for(ev, a.session).and_then(|l| l.kernel.clone());
        let kb = launch_for(ev, b.session).and_then(|l| l.kernel.clone());
        if let (Some(ka), Some(kb)) = (ka, kb) {
            if ka != kb {
                events.push((
                    b.session.start - crate::clock::secs(1),
                    "kernel",
                    format!("Started on kernel {kb} (the start before was on {ka})"),
                ));
            }
        }
    }
    // A Proton that was updated in its folder (proton-cachyos, Valve's): the same name, another
    // build. For the ones this game ran on.
    let mut seen: Vec<&str> = Vec::new();
    for tool in all.iter().filter_map(|s| s.session.tool.as_deref()) {
        if seen.iter().any(|x| crate::advice::same_tool(x, tool)) {
            continue;
        }
        seen.push(tool);
        for (at, from, to) in ev.builds.updates(tool) {
            events.push((
                at,
                "proton",
                format!("{} updated: {from} → {to}", crate::compat::friendly(tool)),
            ));
        }
    }
    // Changes you made yourself, outside CachyPlay.
    for c in &ev.notes.my_changes {
        if let Ok(at) = c.at.parse::<DateTime>() {
            events.push((at, "mine", format!("You changed: {}", c.text)));
        }
    }
    for g in &ev.notes.in_game {
        if let Ok(at) = g.at.parse::<DateTime>() {
            let text = if g.text.is_empty() {
                "You cleared the in-game settings you had written down".to_string()
            } else {
                format!("In-game settings: {}", g.text)
            };
            events.push((at, "mine", text));
        }
    }
    // Two or more different things changed between two starts, and the game behaved differently
    // after: neither start says which of them did it.
    for pair in by_time.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.bad() == b.bad() {
            continue;
        }
        let what = super::changed_between(ev, a.session.start, Some(b.session.start));
        if what.len() > 1 {
            events.push((
                b.session.start - crate::clock::secs(1),
                "many",
                format!(
                    "{} things changed since the start before ({}), so it isn't clear which one made the difference",
                    what.len(),
                    what.join("; ")
                ),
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
        // A game or driver update in the day before the first start is often why it started:
        // show it too.
        let from = |f: DateTime| match what {
            "game" | "driver" | "proton" => f - crate::clock::hours(24),
            _ => f,
        };
        if first.is_some_and(|f| t >= from(f)) {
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

/// "clean run 2 of 3". Two runs adding up to an hour confirm the fix too, and the second says so.
/// Once the fix is confirmed, every later one is just "clean run".
fn clean_text(n: usize, secs_so_far: i64, confirmed: &mut bool) -> String {
    if *confirmed {
        return "clean run".to_string();
    }
    if n >= RUNS_FOR_WORKS {
        *confirmed = true;
        format!("clean run {n} of {RUNS_FOR_WORKS}")
    } else if n >= 2 && secs_so_far >= 3600 {
        *confirmed = true;
        format!("clean run {n}: fix confirmed (over an hour in all)")
    } else {
        format!("clean run {n} of {RUNS_FOR_WORKS}")
    }
}
