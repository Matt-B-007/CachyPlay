// SPDX-License-Identifier: GPL-3.0-or-later
//! Proton advice: which Proton to try next, never one the game already crashed on.

use super::*;

pub(crate) fn tool_display(ev: &Evidence, folder: &str) -> String {
    ev.tools
        .iter()
        .find(|t| t.folder == folder)
        .map(|t| t.display.clone())
        .unwrap_or_else(|| crate::compat::friendly(folder))
}

/// Suggest another compatibility tool, based on which ones were already tried since the trouble
/// began and how they did.
/// How to get the Proton builds that fix the most games, if they aren't installed.
pub(crate) fn install_proton_steps(tools: &[crate::compat::Tool]) -> Vec<String> {
    let has = |needle: &str| {
        tools
            .iter()
            .any(|t| t.name.to_ascii_lowercase().contains(needle))
    };
    let mut v = Vec::new();
    if !has("cachyos") {
        v.push("proton-cachyos isn't installed. It's tuned for CachyOS and fixes many games: install it in a terminal with  sudo pacman -S proton-cachyos  then restart Steam.".into());
    }
    if !has("ge-proton") {
        v.push("GE-Proton isn't installed. It adds fixes for games before Valve's Proton does: get it with ProtonUp-Qt (sudo pacman -S protonup-qt), then restart Steam.".into());
    }
    v
}

/// Whether two Proton names mean the same build: Steam's internal name, the folder name in launch
/// commands, or its friendly form ("GE-Proton11-12-x86_64" = "GE-Proton11-12").
pub fn same_tool(a: &str, b: &str) -> bool {
    crate::compat::canonical(a) == crate::compat::canonical(b)
}

/// How to get one of Valve's numbered Protons ("Proton 10.0"): Steam only lists the installed ones.
pub(crate) fn install_valve_steps(name: &str) -> Vec<String> {
    vec![
        format!("In Steam's Library, open the filter next to the search box, tick Tools, search for \"{name}\", and press Install."),
        "Once it's installed, open this page again: Switch appears here.".into(),
    ]
}

/// The Proton generations this game failed on: generation → the different versions that failed. A
/// generation that has run properly since its last failure isn't in here.
pub(crate) fn failed_generations(ev: &Evidence) -> BTreeMap<u64, BTreeSet<String>> {
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let mut out: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
    for r in ev.runs(&all) {
        let Some(tool) = r.session.tool.as_deref() else {
            continue;
        };
        let build = ev.builds.at(tool, r.session.start);
        let generation = crate::compat::generation_of(tool)
            .or_else(|| crate::compat::generation_of(build?))
            .or_else(|| {
                crate::compat::generation(ev.tools.iter().find(|t| same_tool(&t.folder, tool))?)
            });
        let Some(g) = generation else { continue };
        match r.outcome {
            history::Outcome::Crashed => {
                let version = format!(
                    "{} {}",
                    crate::compat::canonical(tool),
                    build.unwrap_or_default()
                );
                out.entry(g).or_default().insert(version);
            }
            history::Outcome::Played => {
                out.remove(&g);
            }
            _ => {}
        }
    }
    out
}

/// A Proton the game runs well on by itself: nothing in the launch options, no fix from CachyPlay.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ByItself {
    /// "Proton 10.0-4"
    pub proton: String,
    pub starts: usize,
    pub minutes: i64,
    /// What's in the game's launch options now, though it ran well without.
    pub extra: Vec<String>,
    /// Crashes since, each with something added or on another Proton.
    pub crashed: usize,
    /// What was different in those: "PROTON_ENABLE_WAYLAND=1", "GE-Proton11-12".
    pub crashed_with: Vec<String>,
}

impl ByItself {
    /// "It works on Proton 10.0-4 by itself, so nothing needs adding."
    pub fn line(&self) -> String {
        let mut s = if self.crashed == 0 {
            format!(
                "It works on {} by itself, so nothing needs adding.",
                self.proton
            )
        } else {
            format!(
                "It ran well on {} with nothing added, and crashed {} since then with: {}. Try it without that first.",
                self.proton,
                if self.crashed == 1 { "once".to_string() } else { format!("{} times", self.crashed) },
                self.crashed_with.join(", ")
            )
        };
        if !self.extra.is_empty() && self.crashed == 0 {
            s.push_str(&format!(
                " In Steam's launch options now, though it ran well without: {}.",
                self.extra.join(" ")
            ));
        }
        s
    }
}

/// Two clean runs, or an hour in all, on one build of one Proton with nothing added, and no failure
/// that way since the first of them.
pub fn works_by_itself(ev: &Evidence) -> Option<ByItself> {
    const ENOUGH_SECS: i64 = 3600;
    if ev.native_linux.is_some() {
        return None;
    }
    let needed = crate::progress::progress(ev, ev.now()).needed_secs;
    let froze = ev.froze();
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let runs = ev.runs(&all);
    // What was added to a start: launch options, programs, fixes.
    let added = |s: &crashmatch::Session| -> Vec<String> {
        let mut out: Vec<String> = s.settings.iter().chain(&s.args).cloned().collect();
        if !s.through.is_empty() {
            out.push(s.through.clone());
        }
        for l in ev.launches.iter().filter(|l| {
            crate::clock::wall(&l.started_at)
                .is_some_and(|t| crate::clock::between(s.start, t).as_secs().abs() < 60)
        }) {
            out.extend(l.applied.iter().cloned());
            // Only CachyPlay's own record of that start: Steam's launch command isn't known.
            if s.source == "CachyPlay" && l.applied.is_empty() {
                out.extend(l.settings.iter().cloned());
            }
        }
        out
    };
    let named = |s: &crashmatch::Session| s.tool.as_deref().map(|t| ev.builds.exact(t, s.start));
    // Starts with nothing added, newest first.
    let bare: Vec<_> = runs
        .iter()
        .rev()
        .filter(|r| r.session.end.is_some() && added(r.session).is_empty())
        .collect();
    let newest = bare.first()?.session;
    // The exact build: "Proton Experimental" is another Proton after each update.
    let proton = named(newest)?;
    let mut starts = 0;
    let mut secs = 0;
    for r in bare
        .iter()
        .filter(|r| named(r.session).as_ref() == Some(&proton))
        .take_while(|r| r.outcome != history::Outcome::Crashed)
    {
        let note = ev
            .notes
            .get(r.session.start)
            .map_or("", |n| n.kind.as_str());
        let long = r.session.duration().map_or(0, |d| d.as_secs());
        // The player's word where it's needed, and never against it.
        let fine = note == "fine" || (note.is_empty() || note == "quit") && !froze;
        if fine && long >= needed {
            starts += 1;
            secs += long;
        }
    }
    if starts < 2 && secs < ENOUGH_SECS {
        return None;
    }
    let mut crashed_with: Vec<String> = Vec::new();
    let since: Vec<_> = runs
        .iter()
        .filter(|r| r.session.start > newest.start && r.outcome == history::Outcome::Crashed)
        .collect();
    for r in &since {
        let other = named(r.session).filter(|t| *t != proton);
        for x in added(r.session).into_iter().chain(other) {
            if !crashed_with.contains(&x) {
                crashed_with.push(x);
            }
        }
    }
    Some(ByItself {
        proton,
        starts,
        minutes: secs / 60,
        extra: ev
            .user_options
            .split_whitespace()
            .filter(|w| *w != "%command%")
            .map(str::to_string)
            .collect(),
        crashed: since.len(),
        crashed_with,
    })
}

/// It works with nothing added and nothing has gone wrong since: no reason to add or switch
/// anything. A crash, stutter or glitch brings the suggestions back.
pub(crate) fn needs_nothing(ev: &Evidence) -> bool {
    let month = ev.now() - crate::clock::days(30);
    let complaint = ev.sessions.iter().any(|s| {
        s.app_id == ev.app_id
            && s.start > month
            && ev
                .notes
                .get(s.start)
                .is_some_and(|n| n.graphics_problem() && !n.stopped())
    });
    !complaint && works_by_itself(ev).is_some_and(|b| b.crashed == 0)
}

/// The game's newest finished start ran properly, on a Proton it never failed on, after failing on
/// others: this one works, so there's nothing to switch.
pub(crate) fn settled_on_a_good_one(ev: &Evidence, crashed: &[(String, usize)]) -> bool {
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    ev.runs(&all)
        .iter()
        .rfind(|r| r.session.end.is_some())
        .is_some_and(|r| {
            r.outcome == history::Outcome::Played
                && r.session.duration().is_some_and(|d| d.as_secs() >= 600)
                && r.session.tool.as_deref().is_some_and(|t| {
                    !crashed.is_empty() && !crashed.iter().any(|(c, _)| same_tool(c, t))
                })
        })
}

/// The Proton builds this game's GPU driver crashes happened on (folder names, with how many
/// crashes), from every start Steam logged, not just the latest run of failures.
pub(crate) fn crashed_on(ev: &Evidence) -> Vec<(String, usize)> {
    crashed_on_before(ev, None)
}

/// The same, counting only starts that began before `cut` (when given).
pub(crate) fn crashed_on_before(
    ev: &Evidence,
    cut: Option<crate::clock::DateTime>,
) -> Vec<(String, usize)> {
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let mut out: Vec<(String, usize)> = Vec::new();
    for r in ev.runs(&all) {
        if r.outcome != history::Outcome::Crashed || cut.is_some_and(|c| r.session.start >= c) {
            continue;
        }
        let Some(t) = &r.session.tool else { continue };
        match out.iter_mut().find(|(n, _)| same_tool(n, t)) {
            Some(e) => e.1 += 1,
            None => out.push((t.clone(), 1)),
        }
    }
    out
}

pub(crate) fn compat_suggestion(
    ev: &Evidence,
    trouble: Option<&history::Trouble>,
    day: &dyn Fn(DateTime) -> String,
) -> Option<Suggestion> {
    let tried = trouble.map(|t| t.tools_tried()).unwrap_or_default();
    let crashed = crashed_on(ev);
    let crashed_with = |t: &crate::compat::Tool| {
        crashed
            .iter()
            .find(|(f, _)| same_tool(f, &t.folder) || same_tool(f, &t.name))
            .map(|(_, n)| *n)
    };
    let failed: Vec<&(String, usize, usize)> =
        tried.iter().filter(|(_, _, bad)| *bad > 0).collect();
    let mut why = Vec::new();
    if let (Some(t), false) = (trouble, tried.is_empty()) {
        why.push(format!(
            "Since {} it failed with: {}.",
            day(t.first_bad()),
            tried
                .iter()
                .map(|(f, n, bad)| format!("{} ({bad} of {n} starts)", tool_display(ev, f)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
        if let Some(Some(tool)) = t.last_good.map(|g| &g.session.tool) {
            why.push(format!(
                "It last worked with {} on {}.",
                tool_display(ev, tool),
                day(t.last_good.unwrap().session.start)
            ));
        }
    }
    let manual = |display: &str| {
        format!(
            "In Steam: right-click {} → Properties → Compatibility → tick \"Force the use of a specific Steam Play compatibility tool\" → pick {display}.",
            ev.game_name
        )
    };
    // How to switch. A game set to CachyPlay in Steam switches from its next start, with Steam
    // open; picking another Proton in Steam would take it off CachyPlay, so that isn't offered.
    let switch_steps = |display: &str| -> Vec<String> {
        match crate::launchers::store_of(&ev.app_id) {
            crate::launchers::Store::Heroic => {
                return vec![
                    format!("Press Switch below: CachyPlay sets {display} in Heroic's settings for the game, from its next start. Undo puts the previous one back."),
                    format!("Or in Heroic: open {}'s Settings → Wine → Wine version → pick {display}.", ev.game_name),
                ];
            }
            crate::launchers::Store::Lutris => {
                return vec![format!(
                    "In Lutris: right-click {} → Configure → Runner options → Wine version → pick {display} (Lutris lists the Protons in Steam's compatibility tools folder).",
                    ev.game_name
                )];
            }
            crate::launchers::Store::Steam => {}
        }
        if ev.on_compat_tool {
            return vec![format!(
                "Press Switch below. {} is set to CachyPlay in Steam, so it starts on {display} next time, with Steam open. Undo puts it back.",
                ev.game_name
            )];
        }
        let mut steps = vec![
            manual(display),
            "Or press Switch below. If Steam is open, Apply now restarts it to make the change. Undo puts it back.".into(),
        ];
        steps.push(if ev.compat_tool_installed {
            format!("To switch without restarting Steam from now on: in Steam, pick CachyPlay in {}'s Compatibility menu once.", ev.game_name)
        } else {
            "To switch without restarting Steam from now on: Settings › Compatibility tool adds CachyPlay to Steam (experimental); set the game to it once.".into()
        });
        steps
    };

    // Already switched by CachyPlay: report how it went, offer Undo.
    if let Some(name) = &ev.switched_tool {
        let tool = ev.tools.iter().find(|t| &t.name == name).cloned();
        let folder = tool.as_ref().map(|t| t.folder.clone()).unwrap_or_default();
        // Every start on the new Proton since the switch (not just the ones in the crashing spell,
        // which ends once the game stops crashing): (tool, starts, crashes).
        let since_switch: Option<(String, usize, usize)> = ev.switched_at.and_then(|at| {
            let crashes: Vec<&CrashEvent> = ev.events.iter().collect();
            let on_it: Vec<_> = ev
                .runs(&crashes)
                .into_iter()
                .filter(|r| {
                    r.session.start > at
                        && r.session.end.is_some()
                        && r.session
                            .tool
                            .as_deref()
                            .is_some_and(|t| same_tool(t, &folder) || same_tool(t, name))
                })
                .collect();
            let bad = on_it
                .iter()
                .filter(|r| r.outcome == history::Outcome::Crashed)
                .count();
            let long = on_it.iter().any(|r| {
                r.session
                    .duration()
                    .is_some_and(|d| d.as_secs() >= history::SHORT)
            });
            (bad > 0 || long).then(|| (folder.clone(), on_it.len(), bad))
        });
        let with: Vec<&(String, usize, usize)> = since_switch
            .iter()
            .chain(tried.iter().filter(|(f, _, _)| same_tool(f, &folder)))
            .take(1)
            .collect();
        // Switched to the Proton it was already crashing on: nothing to test, it's ruled out.
        let before = tool.as_ref().and_then(|t| {
            let since = ev.switched_at?;
            // Only crashes from before the switch: one after it is the test failing, not a reason
            // the switch couldn't have helped.
            let n = crashed_on_before(ev, Some(since))
                .iter()
                .find(|(f, _)| same_tool(f, &t.folder) || same_tool(f, &t.name))
                .map(|(_, n)| *n)?;
            let after = ev
                .events
                .iter()
                .filter(|e| e.app_id.as_deref() == Some(ev.app_id.as_str()) && e.at > since)
                .count();
            Some((n, after))
        });
        if let Some((n, _)) = before {
            why.insert(
                0,
                format!(
                    "The game already crashed on this Proton {n} time{} before the switch, so it can't be the fix.",
                    if n == 1 { "" } else { "s" }
                ),
            );
        }
        let status = match with.first() {
            _ if before.is_some() => Status::DidntHelp,
            Some((_, _, bad)) if *bad > 0 => Status::DidntHelp,
            Some(_) => Status::Worked,
            None if trouble.is_none()
                && ev
                    .events
                    .iter()
                    .all(|e| e.app_id.as_deref() != Some(ev.app_id.as_str())) =>
            {
                Status::Worked
            }
            None => Status::Applied,
        };
        return Some(Suggestion {
            id: "compat_tool".into(),
            title: format!(
                "Switched to {}",
                tool.as_ref()
                    .map(|t| t.display.clone())
                    .unwrap_or_else(|| name.clone())
            ),
            why,
            steps: vec!["Undo puts the game back on the compatibility tool it used before.".into()],
            status,
            priority: 20,
            switch_tool: tool,
            switched: true,
            ..Default::default()
        });
    }

    if settled_on_a_good_one(ev, &crashed) {
        return None;
    }
    // Versions of one Proton generation share most of their code. After two of them failed, a
    // third is a poor bet: a different generation comes first.
    let failed_gens = failed_generations(ev);
    let newest_failed = failed_gens.keys().max().copied();
    let spent = |g: Option<u64>| {
        g.is_some_and(|g| {
            failed_gens
                .get(&g)
                .is_some_and(|versions| versions.len() >= 2)
        })
    };
    let any_spent = failed_gens.values().any(|v| v.len() >= 2);
    // Other players say newer Protons are worse for this game, and it failed on a newer one here.
    let older: Option<crate::knownfixes::Known> = ev.known().into_iter().find(|k| {
        let g = crate::compat::generation_of(&k.tool);
        k.kind == "proton"
            && k.newer_worse
            && newest_failed > g
            && g.is_some_and(|g| !failed_gens.contains_key(&g))
    });
    let is_older =
        |t: &crate::compat::Tool| older.as_ref().is_some_and(|k| same_tool(&k.tool, &t.name));
    let used: Vec<&str> = tried.iter().map(|(f, _, _)| f.as_str()).collect();
    let crashed_names: Vec<String> = crashed
        .iter()
        .map(|(f, n)| {
            let shown = ev
                .tools
                .iter()
                .find(|t| same_tool(&t.folder, f))
                .map(|t| t.display.clone())
                .unwrap_or_else(|| crate::compat::friendly(f));
            format!("{shown} ({n} crash{})", if *n == 1 { "" } else { "es" })
        })
        .collect();
    // Prefer CachyOS's own Proton, then GE-Proton, then Valve's Experimental.
    let rank = |t: &crate::compat::Tool| {
        let n = t.name.to_lowercase();
        if n.contains("cachyos") {
            0
        } else if n.contains("ge-proton") {
            1
        } else if n == "proton_experimental" {
            2
        } else if n == "proton_hotfix" {
            // Valve's stopgap for a few games: not one to pick.
            9
        } else {
            3
        }
    };
    let mut candidates: Vec<&crate::compat::Tool> = ev
        .tools
        .iter()
        .filter(|t| !used.iter().any(|u| same_tool(u, &t.folder)))
        .filter(|t| t.name != "proton_hotfix")
        // Lutris can only use the Protons in Steam's compatibility tools folder.
        .filter(|t| {
            crate::launchers::store_of(&ev.app_id) != crate::launchers::Store::Lutris
                || crate::compat::family(&t.name) != "valve"
        })
        // Never the Proton the game already crashed on, or the one it's on now while failing.
        .filter(|t| crashed_with(t).is_none())
        .filter(|t| {
            ev.forced_tool
                .as_deref()
                .is_none_or(|f| !same_tool(f, &t.name))
                || (tried.is_empty() && crashed.is_empty())
        })
        .collect();
    // A build between two of the same kind that both crashed (GE-Proton11-15 between 11-11 and
    // 11-16) is the least likely to differ: it goes last.
    let sandwiched = |t: &crate::compat::Tool| {
        let fam = crate::compat::family(&t.name);
        if fam == "valve" {
            return false; // different generations, not builds of one
        }
        let v = crate::compat::version_key(&t.name);
        let same: Vec<_> = crashed
            .iter()
            .filter(|(f, _)| crate::compat::family(f) == fam)
            .map(|(f, _)| crate::compat::version_key(f))
            .collect();
        same.iter().any(|x| *x < v) && same.iter().any(|x| *x > v)
    };
    // It crashed on an older GE-Proton and a newer one is installed: that goes first. Each GE
    // release brings newer DXVK and VKD3D-Proton (the Direct3D layers), Wine fixes and fixes for
    // single games, so a newer one often just works.
    let ge_crashed = crashed
        .iter()
        .filter(|(f, _)| crate::compat::family(f) == "ge-proton")
        .map(|(f, _)| (crate::compat::version_key(f), f.clone()))
        .max();
    let newer_ge = ge_crashed.as_ref().and_then(|(v, _)| {
        candidates
            .iter()
            .filter(|t| crate::compat::family(&t.name) == "ge-proton")
            .filter(|t| crate::compat::version_key(&t.name) > *v)
            .filter(|_| older.is_none())
            .filter(|t| !spent(crate::compat::generation(t)))
            .max_by_key(|t| crate::compat::version_key(&t.name))
            .map(|t| t.name.clone())
    });
    // Newest first within each family: GE-Proton11-12 before GE-Proton10-25.
    candidates.sort_by(|a, b| {
        let last = |t| (!is_older(t), spent(crate::compat::generation(t)));
        last(a)
            .cmp(&last(b))
            .then_with(|| sandwiched(a).cmp(&sandwiched(b)))
            .then_with(|| rank(a).cmp(&rank(b)))
            .then_with(|| {
                crate::compat::version_key(&b.name).cmp(&crate::compat::version_key(&a.name))
            })
    });

    if let Some(n) = &newer_ge {
        if let Some(i) = candidates.iter().position(|t| &t.name == n) {
            let t = candidates.remove(i);
            candidates.insert(0, t);
        }
    }
    // A different generation that isn't installed: Valve's own, the newest first.
    let have_other = candidates.first().is_some_and(|t| {
        // Its generation must be known: "a different one" is a claim.
        let g = crate::compat::generation(t);
        is_older(t) || (older.is_none() && g.is_some() && !spent(g))
    });
    let missing: Option<u64> = ((any_spent || older.is_some())
        && !have_other
        && crate::launchers::store_of(&ev.app_id) == crate::launchers::Store::Steam)
        .then(|| {
            older
                .as_ref()
                .and_then(|k| crate::compat::generation_of(&k.tool))
                .or_else(|| {
                    [10, 9].into_iter().find(|g| {
                        !failed_gens.contains_key(g)
                            && !ev
                                .tools
                                .iter()
                                .any(|t| same_tool(&t.name, &format!("proton_{g}")))
                    })
                })
        })
        .flatten();
    let versions = |g: u64| {
        let mut names: Vec<String> = Vec::new();
        for (f, _) in &crashed {
            let same = ev
                .tools
                .iter()
                .find(|t| same_tool(&t.folder, f))
                .and_then(crate::compat::generation)
                .or_else(|| crate::compat::generation_of(f));
            if same == Some(g) {
                names.push(tool_display(ev, f));
            }
        }
        names.join(" and ")
    };
    let why_other = |why: &mut Vec<String>, shown: &str| {
        for (g, v) in &failed_gens {
            if v.len() >= 2 {
                why.push(format!(
                    "It failed on {} versions of Proton {g} ({}). They share most of their code, so another Proton {g} would likely do the same. {shown} is a different generation.",
                    v.len(),
                    versions(*g)
                ));
            }
        }
        if let Some(k) = &older {
            why.push(format!(
                "Other players: {} {}. {}",
                k.counted(),
                if k.n == 1 {
                    "says the same"
                } else {
                    "say the same"
                },
                k.text
            ));
        }
    };
    if let Some(g) = missing {
        let name = format!("Proton {g}.0");
        why_other(&mut why, &name);
        let mut steps = install_valve_steps(&name);
        if !ev.on_compat_tool {
            steps.push(manual(&name));
        }
        return Some(Suggestion {
            id: "compat_tool".into(),
            title: format!("Try Valve's {name} (a different Proton generation)"),
            why,
            steps,
            priority: 2,
            ..Default::default()
        });
    }
    if let Some(next) = candidates.first() {
        let other_generation = (any_spent || older.is_some()) && have_other;
        if other_generation {
            why_other(&mut why, &next.display);
        }
        let newer_ge_first = newer_ge.as_deref() == Some(next.name.as_str());
        if newer_ge_first {
            let older = ge_crashed
                .as_ref()
                .map(|(_, f)| crate::compat::friendly(f))
                .unwrap_or_default();
            why.push(format!(
                "{} is newer than {older}, which it crashed on. Each GE-Proton brings newer \
                 Direct3D layers (DXVK, VKD3D-Proton), Wine fixes and fixes for single games, so \
                 a newer one often just works.",
                next.display
            ));
        }
        if !crashed_names.is_empty() && why.is_empty() {
            why.push(format!("It crashed on: {}.", crashed_names.join(", ")));
        }
        // It worked, then broke: a newer build of the Proton it worked on is a good first try.
        if let Some(last) = super::driver::streak(ev).and_then(|s| s.last_good_tool) {
            if crate::compat::family(&next.name) == crate::compat::family(&last)
                && crate::compat::version_key(&next.name) > crate::compat::version_key(&last)
            {
                why.push(format!(
                    "{} is newer than {}, which it last worked on.",
                    next.display,
                    crate::compat::friendly(&last)
                ));
            }
        }
        // Crashes on Protons picked in Steam count too, not only CachyPlay's switches.
        let different = failed.len().max(crashed.len());
        // Failures in one generation only say nothing about the others.
        let long_shot = (failed.len() >= 2 || crashed.len() >= 3) && failed_gens.len() != 1;
        if long_shot {
            why.push(format!(
                "{different} different versions, from more than one Proton generation, crashed the same way, so Proton probably isn't the cause. Still, it's quick to rule out."
            ));
        } else if why.is_empty() {
            why.push("Some games only work with certain Proton versions.".into());
        }
        if let Some(n) = crate::protonnews::news(ev.ge_release.as_ref(), &ev.tools) {
            why.push(format!(
                "{} is out and not installed yet (you have {}). Install it with ProtonUp-Qt to try it too.",
                n.latest, n.installed
            ));
        }
        Some(Suggestion {
            id: "compat_tool".into(),
            title: if newer_ge_first {
                format!(
                    "Try {} (newer than the GE-Proton it crashed on)",
                    next.display
                )
            } else if other_generation {
                format!("Try {} (a different Proton generation)", next.display)
            } else {
                format!("Try {} for this game", next.display)
            },
            why,
            steps: switch_steps(&next.display),
            // A newer GE-Proton after crashes on an older one is the first thing to try.
            priority: if newer_ge_first || other_generation {
                2
            } else if long_shot {
                55
            } else {
                22
            },
            // Lutris's Wine version is changed in Lutris: no Switch button there.
            switch_tool: (!crate::launchers::is_other(&ev.app_id)
                || crate::launchers::can_switch(&ev.app_id))
            .then(|| (*next).clone()),
            ..Default::default()
        })
    } else if failed.len() >= 2 {
        why.push(
            "Every Proton version you have failed the same way, so switching again won't fix this."
                .into(),
        );
        Some(Suggestion {
            id: "compat_tool".into(),
            title: "Changing the Proton version won't fix this".into(),
            why,
            steps: install_proton_steps(&ev.tools),
            status: Status::DidntHelp,
            priority: 70,
            ..Default::default()
        })
    } else if ev.tools.is_empty() {
        Some(Suggestion {
            id: "compat_tool".into(),
            title: "Try a different Proton version".into(),
            why: if why.is_empty() {
                vec!["Some games only work with certain Proton versions.".into()]
            } else {
                why
            },
            steps: {
                let mut v = vec![manual(
                    "Proton Experimental (or GE-Proton / proton-cachyos)",
                )];
                v.extend(install_proton_steps(&ev.tools));
                v
            },
            priority: 25,
            ..Default::default()
        })
    } else {
        None
    }
}
