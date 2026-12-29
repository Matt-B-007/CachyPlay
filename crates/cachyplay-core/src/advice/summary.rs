// SPDX-License-Identifier: GPL-3.0-or-later
//! The three-line summary (What happened / Why / What to do) and the game's traffic light.

use super::*;

/// Gather the evidence for one game from this PC and work out suggestions.
pub fn for_game(ctx: &crate::manage::Ctx, game: &crate::steam::Game) -> Vec<Suggestion> {
    suggest(&gather(ctx, game, &crate::evidence::kernel_logs()))
}

pub fn gather(
    ctx: &crate::manage::Ctx,
    game: &crate::steam::Game,
    logs: &crate::evidence::KernelLogs,
) -> Evidence {
    gather_with(ctx, game, logs, true)
}

/// [`gather`] without the slow parts, for a decision made just before a game starts: no kernel
/// log (crashes come from CachyPlay's saved history only) and no performance recordings.
pub fn gather_quick(ctx: &crate::manage::Ctx, game: &crate::steam::Game) -> Evidence {
    let no_kernel_log = crate::evidence::KernelLogs {
        this_boot: None,
        previous_boot: None,
    };
    gather_with(ctx, game, &no_kernel_log, false)
}

fn gather_with(
    ctx: &crate::manage::Ctx,
    game: &crate::steam::Game,
    logs: &crate::evidence::KernelLogs,
    with_performance: bool,
) -> Evidence {
    let paths = &ctx.paths;
    let now = crashmatch::now_local();
    let events = crate::evidence::crash_events(paths, Some(ctx), logs, now);
    let names = ctx
        .steam
        .games()
        .into_iter()
        .map(|g| (g.app_id, g.name))
        .collect();
    let found_log = crate::evidence::proton_log(paths, &game.app_id);
    let proton_log_written = found_log.as_ref().map(|(_, w)| *w);
    let proton_log = found_log.and_then(|(p, _)| crate::fsutil::read_capped(&p, 500, 4000));
    let tools = crate::compat::installed(&ctx.steam.root, &ctx.steam.library_folders());
    let proton_layer = proton_log.as_deref().and_then(|l| {
        if l.contains("d3d12.dll") || l.contains("vkd3d") {
            Some("vkd3d".to_string())
        } else if l.contains("dxgi.dll") || l.contains("d3d11.dll") || l.contains("dxvk") {
            Some("dxvk".to_string())
        } else {
            None
        }
    });
    let unity_logs = ctx.steam.unity_logs(game);
    let mut log_findings: Vec<String> = Vec::new();
    for text in proton_log.iter().cloned().chain(
        unity_logs
            .iter()
            .filter_map(|p| crate::fsutil::read_capped(p, 300, 3000)),
    ) {
        log_findings.extend(
            crate::diagnose::scan(&text)
                .into_iter()
                .map(|f| f.rule.to_string()),
        );
    }
    log_findings.sort();
    log_findings.dedup();
    let unity = unity_logs
        .first()
        .and_then(|p| crate::fsutil::read_capped(p, 400, 400))
        .map(|t| crate::insights::unity_info(&t, &game.name));
    let run_graphics: Vec<(crate::clock::DateTime, String)> = unity_logs
        .iter()
        .filter_map(|p| {
            let secs = std::fs::metadata(p)
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            let at = crate::clock::from_unix(secs as i64)?.datetime();
            let text = crate::fsutil::read_capped(p, 400, 400)?;
            Some((at, crate::insights::unity_info(&text, &game.name).graphics?))
        })
        .collect();
    let mut sessions = ctx.sessions();
    // Starts through CachyPlay as Steam's compatibility tool: the Proton is in CachyPlay's record.
    crate::compattool::fill_tools(
        &mut sessions,
        &crate::evidence::all_launches(paths),
        &crate::compattool::runs(paths),
    );
    // Heat, power and memory of recorded starts (each file read once; it doesn't change after).
    let cards = if with_performance {
        crate::gpulog::for_game(paths, &game.app_id)
            .into_iter()
            .filter_map(|(at, file)| Some((at, card_verdict(&file, &game.app_id, &events)?)))
            .collect()
    } else {
        vec![]
    };
    let performance = if !with_performance {
        Vec::new()
    } else {
        let mine: Vec<&crate::crashmatch::Session> = sessions
            .iter()
            .filter(|s| s.app_id == game.app_id)
            .collect();
        crate::perf::for_game(&ctx.paths, &mine)
    };
    let events_for_switch = events.clone();
    let crash_refs: Vec<&CrashEvent> = events.iter().collect();
    let working = crate::insights::working_games(&sessions, &crash_refs, &game.app_id, 60, now)
        .into_iter()
        .take(4)
        .filter_map(|(id, minutes, tool)| {
            let g = ctx.steam.find_game(&id)?;
            let launch_options = ctx.status(&g).map(|s| s.user_options).unwrap_or_default();
            Some(crate::insights::WorkingGame {
                app_id: id,
                name: g.name,
                minutes,
                tool,
                launch_options,
            })
        })
        .collect();
    let launches: Vec<LaunchRecord> = crate::evidence::all_launches(paths)
        .into_iter()
        .filter(|l| l.app_id == game.app_id)
        .collect();
    let status = ctx.status(game).ok();
    let worked_elsewhere = worked_elsewhere(ctx, game, &sessions);
    let ev = Evidence {
        app_id: game.app_id.clone(),
        game_name: game.name.clone(),
        game_updated: game
            .last_updated
            // Steam stores the time in UTC; everything else here is the PC's own clock.
            .and_then(crate::clock::from_unix)
            .map(|t| t.datetime()),
        events,
        names,
        layers: vklayers::detect(&paths.home),
        // Only this PC's graphics driver and the kernel it runs: Mesa updates on an NVIDIA PC, or
        // the LTS kernel when it isn't booted, can't have caused anything.
        driver_updates: {
            let root = crate::pccheck::Root::system();
            let nvidia = crate::kernels::nvidia_loaded(&root);
            let running = crate::kernels::running_package(&root);
            crate::evidence::read_driver_updates()
                .into_iter()
                .filter(|u| crate::kernels::relevant(&u.package, nvidia, running.as_deref()))
                .collect()
        },
        log_findings,
        proton_layer,
        has_proton_log: proton_log.is_some(),
        proton_log_written,
        is_unity: !unity_logs.is_empty(),
        // A Unity log is proof enough when the files don't say.
        engine: match crate::engine::detect(&game.install_dir) {
            crate::engine::Engine::Unknown if !unity_logs.is_empty() => {
                crate::engine::Engine::Unity
            }
            e => e,
        },
        performance,
        run_graphics,
        uses_proton: ctx.steam.compatdata(game).is_some()
            || ctx.steam.compat_tool(&game.app_id).is_some(),
        launches,
        fixes: crate::fixes::load(paths, &game.app_id),
        cachyplay_on: status.as_ref().map(|s| s.applied).unwrap_or(false),
        on_compat_tool: status.as_ref().is_some_and(|s| s.via_compat_tool),
        native_linux: match crate::launchers::find(&ctx.steam.home, &game.app_id) {
            Some(o) => o.linux.then(|| "the game's Linux version".to_string()),
            None => crate::native::runs_natively(
                ctx.steam.compat_tool(&game.app_id).as_deref(),
                &game.install_dir,
            ),
        },
        other_kernels: {
            let root = crate::pccheck::Root::system();
            crate::kernels::others(&root, crate::kernels::nvidia_loaded(&root) == Some(true))
        },
        gpu_model: crate::report::details::nvidia_model(&crate::report::details::Sources::system(
            paths,
        )),
        nvidia_driver: crate::report::details::nvidia_version(
            &crate::report::details::Sources::system(paths),
        ),
        compat_tool_installed: crate::compattool::is_installed(&ctx.steam.root),
        steam_play: Some(
            ctx.steam
                .play_records(&ctx.account.account_id)
                .get(&game.app_id)
                .copied()
                .unwrap_or_default(),
        ),
        sessions,
        user_options: status.map(|s| s.user_options).unwrap_or_default(),
        cards,
        builds: crate::protonbuilds::Builds::read(paths, &tools),
        // Set to CachyPlay in Steam: the Proton it runs on is CachyPlay's choice.
        forced_tool: match ctx.steam.compat_tool(&game.app_id) {
            Some(n) if n == crate::compattool::NAME => {
                crate::compattool::resolve(paths, &game.app_id, &tools).map(|t| t.name)
            }
            other => other,
        },
        tools,
        ge_release: crate::protonnews::cached(&ctx.paths),
        switched_tool: crate::compat::switched_to(ctx, &game.app_id),
        switched_at: crate::compat::switched_at(ctx, &game.app_id),
        notes: crate::notes::load(paths, &game.app_id),
        now: None,
        worked_elsewhere,
        tries: crate::tries::load(paths, &game.app_id),
        nvidia_switch_helped: nvidia_switch_helped(ctx, &events_for_switch),
        unity,
        anti_cheat: crate::insights::anti_cheat(&game.app_id, &game.install_dir),
        working,
    };
    ev
}

/// The verdict on one recording, kept in memory until the file or the crash it's about changes.
fn card_verdict(
    file: &std::path::Path,
    app_id: &str,
    events: &[CrashEvent],
) -> Option<crate::gpulog::Verdict> {
    type Kept = BTreeMap<(std::path::PathBuf, u64, usize), Option<crate::gpulog::Verdict>>;
    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(BTreeMap::new());
    let size = std::fs::metadata(file).ok()?.len();
    let mine: Vec<DateTime> = events
        .iter()
        .filter(|e| e.app_id.as_deref() == Some(app_id))
        .map(|e| e.at)
        .collect();
    let key = (file.to_path_buf(), size, mine.len());
    let kept = || KEPT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = kept().get(&key) {
        return v.clone();
    }
    let samples = crate::gpulog::parse(&std::fs::read_to_string(file).ok()?);
    let (first, last) = (samples.first()?.at, samples.last()?.at);
    let crash = mine
        .into_iter()
        .find(|t| *t >= first && *t <= last + crate::clock::secs(10));
    let v = crate::gpulog::verdict(&samples, crash);
    let mut all = kept();
    if all.len() > 200 {
        all.clear();
    }
    all.insert(key, v.clone());
    v
}

/// Green: runs fine. Yellow: works with a fix, or not sure yet. Red: broken right now. Grey:
/// not played since CachyPlay has been watching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    Green,
    Yellow,
    Red,
    Grey,
}

/// The three lines at the top of a game: what happened, why, what to do.
#[derive(Debug, Clone, Serialize)]
pub struct Summary {
    pub light: Light,
    pub what: String,
    pub why: Option<String>,
    pub todo: Option<String>,
    /// The suggestion behind the "Fix it" button, if one can be applied with a click.
    pub fix_id: Option<String>,
    pub fix_label: Option<String>,
}

pub(crate) fn confidence_word(c: Confidence) -> &'static str {
    match c {
        Confidence::Likely => "Likely",
        Confidence::Possible => "Possibly",
        Confidence::Unsure => "Long shot",
    }
}

/// Lower-case the first letter, for joining a title into a sentence.
pub(crate) fn sentence_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f)
            if !s.starts_with("CachyPlay") && !s.starts_with("Proton") && !s.starts_with("GE-") =>
        {
            f.to_lowercase().collect::<String>() + c.as_str()
        }
        Some(f) => f.to_string() + c.as_str(),
        None => String::new(),
    }
}

pub fn summary(ev: &Evidence, suggestions: &[Suggestion]) -> Summary {
    let crashes = ev.runs(&ev.events.iter().collect::<Vec<_>>());
    let trouble = history::trouble(&crashes);
    let game_crashes = ev.game_events().len();
    let last_launch = ev.launches.last();
    let day = |t: DateTime| t.strftime("%b %-d").to_string();

    let worked_fix = suggestions
        .iter()
        .any(|s| s.fix.is_some() && s.status == Status::Worked);
    let blocked = suggestions
        .iter()
        .any(|s| s.id == "anti_cheat" && s.confidence == Confidence::Likely);
    // The status steps decide first: a change being tested, or clean play since the last problem.
    let prog = crate::progress::progress(ev, ev.now());
    let asks = suggestions.iter().any(|s| s.ask_verdict);
    if !blocked && prog.fix_label.is_some() && prog.stage != crate::progress::Stage::NotWorking {
        use crate::progress::Stage;
        return Summary {
            light: prog.light,
            what: format!("{}.", prog.headline),
            why: prog.detail.clone(),
            todo: Some(match prog.stage {
                _ if prog.ask_online.is_some() => {
                    "Answer \"Was that online?\" under History so the last start can count.".into()
                }
                _ if !ev.cachyplay_on && !prog.fix_label.as_deref().is_some_and(|l| l.starts_with("Switch to")) => {
                    "Turn on the CachyPlay switch for this game so the fix is used, then start the game from Steam.".into()
                }
                _ if asks => "Tell CachyPlay below whether it works now.".into(),
                Stage::WorksWithFix => "Nothing to do. Keep the fix on.".into(),
                Stage::SeemsToWork => format!(
                    "Keep playing as usual; a clean run is {}.",
                    prog.needed_text
                ),
                _ => format!("Start the game from {} as usual to try it.", crate::launchers::launcher_name(&ev.app_id)),
            }),
            fix_id: None,
            fix_label: None,
        };
    }
    if !blocked && prog.stage == crate::progress::Stage::RunsFine {
        return Summary {
            light: Light::Green,
            what: format!("{}.", prog.headline),
            why: prog.detail.clone(),
            todo: None,
            fix_id: None,
            fix_label: None,
        };
    }
    // A fix (or Proton switch) that's applied and hasn't failed: try that before anything else.
    let pending = suggestions.iter().find(|s| {
        (s.fix.is_some() || s.switched) && matches!(s.status, Status::Applied | Status::Worked)
    });
    if let (Some(p), false, None) = (pending, blocked, &prog.fix_label) {
        let worked = p.status == Status::Worked;
        return Summary {
            light: Light::Yellow,
            what: if worked {
                format!("It has run since you applied \"{}\".", p.title)
            } else {
                format!("You applied \"{}\". It hasn't been played since.", p.title)
            },
            why: Some("If it crashes again, CachyPlay marks that fix as not helping and suggests the next one.".into()),
            todo: Some(if p.ask_verdict {
                "Tell CachyPlay below whether it works now.".into()
            } else {
                format!("Start the game from {} as usual to try it.", crate::launchers::launcher_name(&ev.app_id))
            }),
            fix_id: None,
            fix_label: None,
        };
    }
    let (light, what) = if !blocked && prog.fix_label.is_some() {
        (Light::Red, format!("{}.", prog.headline))
    } else if blocked {
        (
            Light::Red,
            format!("{} can't be played online on Linux.", ev.game_name),
        )
    } else if let Some(t) = &trouble {
        let n = t.since.len();
        let crash_part = if t.crash_count() > 0 {
            ", with a graphics driver crash"
        } else {
            ""
        };
        (
            Light::Red,
            if n == 1 {
                format!(
                    "It failed the last time you started it ({}){crash_part}.",
                    day(t.first_bad())
                )
            } else {
                format!(
                    "Every start since {} failed ({}){crash_part}.",
                    day(t.first_bad()),
                    t.starts_text()
                )
            },
        )
    } else if let Some(r) = crashes
        .iter()
        .rev()
        .find(|r| r.session.end.is_some())
        .filter(|r| r.said)
    {
        let how = match ev.notes.get(r.session.start).map(|n| n.kind.as_str()) {
            Some("froze") => "The picture froze",
            Some("black_screen") => "The screen stayed black",
            _ => "It crashed",
        };
        (
            Light::Red,
            format!(
                "{how} the last time you played ({}, after {}).",
                day(r.session.start),
                history::duration_text(r.session.duration().unwrap_or_default())
            ),
        )
    } else if game_crashes > 0 {
        (
            Light::Red,
            format!(
                "The graphics driver crashed {} while it ran.",
                if game_crashes == 1 {
                    "once".to_string()
                } else {
                    format!("{game_crashes} times")
                }
            ),
        )
    } else if last_launch.is_some_and(|l| l.running) {
        (
            Light::Yellow,
            "It's running now (or stopped responding).".into(),
        )
    } else if last_launch.is_some_and(|l| l.failed) {
        (Light::Red, "The last start closed early.".into())
    } else if worked_fix {
        (
            Light::Green,
            "It works with a fix CachyPlay applied.".into(),
        )
    } else if crashes
        .iter()
        .rev()
        .take(3)
        .any(|r| r.outcome == history::Outcome::Played)
        || last_launch.is_some_and(|l| !l.failed)
    {
        (Light::Green, "It's been running fine.".into())
    } else {
        (
            Light::Grey,
            "Not played since CachyPlay started watching.".into(),
        )
    };

    let actionable = |s: &&Suggestion| s.status != Status::DidntHelp;
    let top = if light == Light::Green {
        None
    } else {
        suggestions.iter().find(actionable)
    };
    let why = top.map(|s| {
        format!(
            "{}: {}.",
            confidence_word(s.confidence),
            sentence_case(&s.title).trim_end_matches('.')
        )
    });
    // "Fix it" applies the first suggestion that can be done with one click and hasn't been tried.
    let fix = if light == Light::Green {
        None
    } else {
        suggestions.iter().find(|s| {
            (s.fix.is_some() || s.switch_tool.is_some()) && s.status == Status::New && !s.switched
        })
    };
    let todo = match (top, fix) {
        (Some(t), _) if t.fix.is_none() && t.switch_tool.is_none() && !t.steps.is_empty() => {
            Some(t.steps[0].clone())
        }
        (_, Some(f)) => Some(match (&f.fix, &f.switch_tool) {
            (Some(x), _) => format!("Press Fix it to try: {}.", x.label),
            (None, Some(t)) => format!("Press Fix it to switch to {}.", t.display),
            _ => unreachable!(),
        }),
        (Some(t), None) => t.steps.first().cloned(),
        (None, None) => None,
    };
    Summary {
        light,
        what,
        why,
        todo,
        fix_id: fix.map(|f| f.id.clone()),
        fix_label: fix.map(|f| match (&f.fix, &f.switch_tool) {
            (Some(x), _) => x.label.clone(),
            (None, Some(t)) => format!("Switch to {}", t.display),
            _ => String::new(),
        }),
    }
}
