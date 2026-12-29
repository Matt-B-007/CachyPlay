// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything the game page shows, gathered from the PC, and applying a suggestion.

use super::*;

/// Everything the game page shows, worked out in one go.
#[derive(Debug, Clone, Serialize)]
pub struct Insights {
    /// The Proton it runs well on with nothing added, once it has shown that.
    pub by_itself: Option<super::proton::ByItself>,
    /// Two or more things that changed since the last start (or between the last two), in a game
    /// with recent trouble: a warning that the next result won't say which one did it.
    pub changed_at_once: Vec<String>,
    /// The game's own settings, as the player last wrote them.
    pub in_game: String,
    /// "Set to: Proton 10.0-4 · Last start: proton-cachyos-slr (11.0-20261015)".
    pub proton_line: String,
    /// What other players found for this game, and where each stands here.
    pub players: Vec<crate::knownfixes::Shown>,
    /// The newest report that list was counted from ("Nov 2, 2026").
    pub players_read_up_to: String,
    pub suggestions: Vec<Suggestion>,
    pub summary: Summary,
    /// How this game is set up, next to games that run fine.
    pub this_setup: crate::insights::WorkingGame,
    pub this_graphics: Option<String>,
    /// Protons this game had GPU crashes on: (Steam's internal name or folder, how many), so
    /// switching back to one can be questioned first.
    pub crashed_protons: Vec<(String, usize)>,
    pub working: Vec<crate::insights::WorkingGame>,
    pub anti_cheat: Option<crate::insights::AntiCheat>,
    pub developer_report: String,
    pub discussions_url: String,
    /// Prefilled "this fix worked" links, by suggestion id, for fixes that worked.
    pub share_urls: BTreeMap<String, String>,
    /// Earlier copies of the game's Windows files kept by "Reset".
    pub kept_prefixes: usize,
    /// Space the kept copies use, e.g. "3.2 GB".
    pub kept_size: Option<String>,
    pub has_prefix: bool,
    /// Status steps (testing / seems to work / works with a fix) and the clean-run target.
    pub progress: crate::progress::Progress,
    /// Starts, newest first, with dividers for fixes and updates.
    pub timeline: Vec<crate::progress::Item>,
    /// "Find the cause": tests in order, and what's been ruled out.
    pub find_cause: crate::triage::FindCause,
    /// Vulkan add-ons installed on this PC, and whether each actually loads into games.
    pub layers: Vec<LayerInfo>,
    /// Text for NVIDIA's forum, when the NVIDIA report is suggested.
    pub nvidia_report: Option<String>,
    pub shader_cache_aside: bool,
    /// Everything CachyPlay applies to this game right now, each with its own Undo.
    pub applied: Vec<AppliedItem>,
    /// Changes made since the game last started (to warn before stacking another).
    pub changed_since_start: Vec<String>,
    pub performance: PerfView,
    /// The game's engine, for the tag beside its name. `None` when it isn't recognised.
    pub engine: Option<EngineTag>,
    /// The Proton to start on, with reasons (before the first start, and until a start shows
    /// which works). Only a suggestion: nothing changes until the person presses the button.
    pub proton_pick: Option<crate::protonpick::ProtonPick>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct EngineTag {
    /// "Unity", "Godot", "Blam!".
    pub name: String,
    /// "6", "2022.3", "4.3", when the game's files or log say.
    pub version: Option<String>,
    /// What it is and which graphics options CachyPlay counts for it.
    pub about: String,
}

/// The tag for a game's engine. Unity's version comes from its log ("6000.0.74f1" is Unity 6).
pub fn engine_tag(
    engine: crate::engine::Engine,
    files_version: Option<String>,
    unity: Option<&crate::insights::UnityInfo>,
) -> Option<EngineTag> {
    if engine == crate::engine::Engine::Unknown {
        return None;
    }
    let version = match engine {
        crate::engine::Engine::Unity => unity.and_then(|u| u.engine.as_deref()).map(|v| {
            let mut parts = v.split('.');
            let major = parts.next().unwrap_or(v);
            let minor = parts.next();
            match (major.strip_suffix("000"), minor) {
                // Unity 6 and later: 6000.0 is "6", 6000.1 is "6.1".
                (Some(n), Some("0") | None) if major.len() == 4 => n.to_string(),
                (Some(n), Some(m)) if major.len() == 4 => format!("{n}.{m}"),
                (_, Some(m)) => format!("{major}.{m}"),
                (_, None) => major.to_string(),
            }
        }),
        _ => files_version,
    };
    Some(EngineTag {
        name: engine.name().to_string(),
        version,
        about: engine.about(),
    })
}

/// Frame-time recordings for the window: the Overview's Performance card and History.
#[derive(Debug, Clone, Serialize)]
pub struct PerfView {
    /// MangoHud is installed, so starts can be recorded.
    pub available: bool,
    /// "off", "next" or "every".
    pub mode: &'static str,
    /// Newest first, at most six.
    pub recordings: Vec<crate::perf::Recorded>,
    /// The newest fix checked against the recordings before and after it.
    pub compare: Option<crate::perf::Compare>,
    /// Recording every start, but it has run smoothly since: no need to keep recording.
    pub stop_hint: bool,
    /// The player said a start felt laggy, and its recording was smooth: likely the connection.
    pub connection: Option<String>,
}

fn perf_view(ctx: &crate::manage::Ctx, ev: &Evidence) -> PerfView {
    let recs = &ev.performance;
    let mode = crate::perf::mode(&ctx.paths, &ev.app_id);
    let compare = ev
        .fixes
        .fixes
        .iter()
        .filter(|f| !f.temporary)
        .filter_map(|f| Some((f, crate::clock::wall(&f.applied_at)?)))
        .max_by_key(|x| x.1)
        .and_then(|(f, at)| {
            let cause =
                f.id.starts_with("frame_cap")
                    .then_some(crate::perf::Cause::Heat);
            crate::perf::compare(recs, &f.label, at, cause)
        });
    let last_two_smooth =
        !recs.is_empty() && recs.iter().rev().take(2).all(|r| r.recording.smooth());
    let connection = recs.iter().rev().find_map(|r| {
        let laggy = ev
            .notes
            .get(r.start)
            .is_some_and(|n| matches!(n.kind.as_str(), "network" | "stutter"));
        (laggy && r.recording.smooth()).then(|| {
            format!(
                "You said it felt laggy, but the frames were smooth the whole time ({:.0} FPS at the slowest moments). The lag was most likely the connection or the game's server, which CachyPlay can't see.",
                r.recording.low_fps
            )
        })
    });
    PerfView {
        available: ev
            .layers
            .iter()
            .any(|l| l.name.to_lowercase().contains("mangohud")),
        mode,
        recordings: recs.iter().rev().take(6).cloned().collect(),
        compare,
        stop_hint: mode == "every" && last_two_smooth,
        connection,
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct AppliedItem {
    /// "fix", "settings", "proton", "shader_cache"
    pub kind: &'static str,
    pub id: String,
    pub label: String,
    /// "Nov 25 21:31"
    pub since: String,
    /// The game's log or a crash says it made things worse.
    pub worse: Option<String>,
    pub temporary: bool,
    /// Clean runs while it was in place: undoing a fix that proved itself asks first.
    pub clean_runs: usize,
    /// Why undoing it may be a mistake: "The crashes started after the graphics driver update on
    /// Dec 2, not with this fix."
    pub caution: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LayerInfo {
    pub name: String,
    pub what: String,
    /// Loads into every Vulkan game unless turned off.
    pub active: bool,
    /// Ships with Steam, Mesa, the NVIDIA driver or gamescope.
    pub trusted: bool,
}

/// Games here that run once NVIDIA's raw access chains are off: the fix is on, they've played 2+
/// minutes since, and they haven't crashed since.
pub(crate) fn nvidia_switch_helped(ctx: &crate::manage::Ctx, events: &[CrashEvent]) -> Vec<String> {
    let launches = crate::evidence::all_launches(&ctx.paths);
    let mut out = Vec::new();
    for app in crate::fixes::games_with_fixes(&ctx.paths) {
        let Some(f) = crate::fixes::load(&ctx.paths, &app)
            .fixes
            .into_iter()
            .find(|f| f.id == "nvidia_raw_access_chains")
        else {
            continue;
        };
        let Some(on) = crate::clock::wall(&f.applied_at) else {
            continue;
        };
        let played = launches
            .iter()
            .any(|l| l.app_id == app && l.started_at > f.applied_at && l.runtime_secs >= 120.0);
        let crashed = events
            .iter()
            .any(|e| e.app_id.as_deref() == Some(app.as_str()) && e.at > on);
        // Only when it's the switch that made the difference: if the game also got well past
        // its old crash point without the switch (after its last crash), something else did it.
        let last_crash = events
            .iter()
            .filter(|e| e.app_id.as_deref() == Some(app.as_str()))
            .map(|e| e.at)
            .max();
        let label = format!("Fix: {}", f.label);
        let fine_without = launches.iter().any(|l| {
            l.app_id == app
                && !l.running
                && !l.applied.contains(&label)
                && l.runtime_secs >= 25.0
                && crate::clock::wall(&l.started_at)
                    .is_some_and(|t| last_crash.is_some_and(|c| t > c))
        });
        if played && !crashed && !fine_without {
            out.push(ctx.steam.find_game(&app).map(|g| g.name).unwrap_or(app));
        }
    }
    out
}

pub(crate) fn unity_of(
    ctx: &crate::manage::Ctx,
    game: &crate::steam::Game,
) -> Option<crate::insights::UnityInfo> {
    ctx.steam
        .unity_logs(game)
        .first()
        .and_then(|p| crate::fsutil::read_capped(p, 400, 200))
        .map(|t| crate::insights::unity_info(&t, &game.name))
}

/// Fixes that worked for a *similar* game here: (game name, fix id, why they're similar). One fix
/// rarely fixes every game: a graphics-mode fix only carries over between games on the same
/// Unity version and default graphics mode, and a translation-layer fix only between games using
/// the same graphics mode and hitting the same NVIDIA error. Anything else isn't mentioned.
pub(crate) fn worked_elsewhere(
    ctx: &crate::manage::Ctx,
    game: &crate::steam::Game,
    sessions: &[crate::crashmatch::Session],
) -> Vec<(String, String, String)> {
    let paths = &ctx.paths;
    let launches = crate::evidence::all_launches(paths);
    let now = crate::clock::now_local();
    let events =
        crate::evidence::crash_events(paths, Some(ctx), &crate::evidence::kernel_logs(), now);
    let hangs = |app: &str| {
        events.iter().any(|e| {
            e.app_id.as_deref() == Some(app) && e.faults.iter().any(|f| f.xid == Some(109))
        })
    };
    let me = unity_of(ctx, game);
    let major = |u: &crate::insights::UnityInfo| {
        u.engine
            .as_deref()
            .map(|e| e.split('.').next().unwrap_or(e).to_string())
    };
    // The mode a game runs in by itself (before any forcing): a forced log doesn't say, so assume
    // Unity's default on Windows.
    let default_mode = |u: &crate::insights::UnityInfo| {
        if u.forced {
            "Direct3D 11".to_string()
        } else {
            u.graphics.clone().unwrap_or_default()
        }
    };
    let mut out = Vec::new();
    for app in crate::fixes::games_with_fixes(paths)
        .into_iter()
        .filter(|a| *a != game.app_id)
    {
        let Some(other) = ctx.steam.find_game(&app) else {
            continue;
        };
        let them = unity_of(ctx, &other);
        for f in crate::fixes::load(paths, &app)
            .fixes
            .into_iter()
            .filter(|f| !f.temporary && f.id != crate::fixes::YOUR_SETTINGS)
        {
            let ran = launches
                .iter()
                .filter(|l| l.app_id == app && l.started_at > f.applied_at && !l.running)
                .any(|l| l.runtime_secs >= history::PLAYED as f64);
            if !(f.verdict == Some(true) || (f.verdict.is_none() && ran)) {
                continue;
            }
            let similar = match f.id.as_str() {
                "unity_d3d12" | "unity_vulkan" => match (&me, &them) {
                    (Some(a), Some(b))
                        if major(a).is_some()
                            && major(a) == major(b)
                            && default_mode(a) == default_mode(b) =>
                    {
                        Some(format!(
                            "also Unity {}, same default graphics mode",
                            major(a).unwrap_or_default()
                        ))
                    }
                    _ => None,
                },
                "nvidia_raw_access_chains" => {
                    let mode =
                        |u: &Option<crate::insights::UnityInfo>| u.as_ref().map(default_mode);
                    (hangs(&game.app_id) && hangs(&app) && mode(&me) == mode(&them))
                        .then(|| "same NVIDIA Xid 109 hang, same graphics mode".to_string())
                }
                _ => None,
            };
            if let Some(why) = similar {
                out.push((other.name.clone(), f.id, why));
            }
        }
    }
    // Graphics modes typed into Steam's launch options by the player (like -dx12) count too: a
    // game that hung with Xid 109 and has run long and clean with the option since.
    let mut seen: Vec<String> = out.iter().map(|x| x.0.clone()).collect();
    for (id, probe) in [
        ("unity_d3d12", "-force-d3d12"),
        ("unity_vulkan", "-force-vulkan"),
    ] {
        for s in sessions.iter().filter(|s| {
            s.app_id != game.app_id
                && s.args
                    .iter()
                    .any(|a| crate::progress::same_option(a, probe))
                && s.duration().is_some_and(|d| d.as_secs() >= history::PLAYED)
        }) {
            let Some(other) = ctx.steam.find_game(&s.app_id) else {
                continue;
            };
            // Only a spelling the other game's engine reads shows it really ran that way.
            let engine = crate::engine::detect(&other.install_dir);
            if !s
                .args
                .iter()
                .any(|a| crate::engine::same_option(engine, a, probe))
            {
                continue;
            }
            let crashed_with_it = events.iter().any(|e| {
                e.app_id.as_deref() == Some(s.app_id.as_str())
                    && sessions.iter().any(|x| {
                        x.app_id == s.app_id
                            && x.args
                                .iter()
                                .any(|a| crate::engine::same_option(engine, a, probe))
                            && e.at >= x.start
                            && x.end.is_none_or(|end| e.at <= end)
                    })
            });
            if seen.contains(&other.name) || !hangs(&s.app_id) || crashed_with_it {
                continue;
            }
            let them = unity_of(ctx, &other);
            if let (Some(a), Some(b)) = (&me, &them) {
                if major(a).is_some() && major(a) == major(b) && default_mode(a) == default_mode(b)
                {
                    out.push((
                        other.name.clone(),
                        id.to_string(),
                        format!(
                            "also Unity {}, same default graphics mode; set in its Steam launch options",
                            major(a).unwrap_or_default()
                        ),
                    ));
                    seen.push(other.name.clone());
                }
            }
        }
    }
    out
}

pub fn insights(ctx: &crate::manage::Ctx, game: &crate::steam::Game) -> Insights {
    let ev = gather(ctx, game, &crate::evidence::kernel_logs());
    let suggestions = suggest(&ev);
    let parse = |t: &str| crate::clock::wall(t);
    let mut applied: Vec<AppliedItem> = ev
        .fixes
        .fixes
        .iter()
        .map(|f| AppliedItem {
            kind: match f.id.as_str() {
                crate::fixes::YOUR_SETTINGS => "settings",
                "shader_cache" => "shader_cache",
                _ => "fix",
            },
            id: f.id.clone(),
            label: f.label.clone(),
            since: parse(&f.applied_at)
                .map(crate::clock::short)
                .unwrap_or_default(),
            worse: suggestions
                .iter()
                .find(|s| {
                    s.fix.as_ref().is_some_and(|x| x.id == f.id) && s.status == Status::DidntHelp
                })
                .and_then(|s| s.why.first().cloned()),
            temporary: f.temporary,
            clean_runs: parse(&f.applied_at)
                .map(|t| ev.clean_runs_since(t))
                .unwrap_or(0),
            caution: parse(&f.applied_at)
                .and_then(|t| ev.driver_broke_after(t))
                .map(|at| {
                    format!(
                        "The crashes started after the graphics driver update on {}, not with this fix.",
                        at.strftime("%b %-d")
                    )
                }),
        })
        .collect();
    if let Some(tool) = &ev.switched_tool {
        applied.push(AppliedItem {
            kind: "proton",
            id: format!("proton:{tool}"),
            label: format!("Switch to {}", crate::compat::friendly(tool)),
            since: ev.switched_at.map(crate::clock::short).unwrap_or_default(),
            worse: None,
            temporary: false,
            clean_runs: ev.switched_at.map(|t| ev.clean_runs_since(t)).unwrap_or(0),
            caution: ev.switched_at.and_then(|t| ev.driver_broke_after(t)).map(|at| {
                format!(
                    "The crashes started after the graphics driver update on {}, not with this switch.",
                    at.strftime("%b %-d")
                )
            }),
        });
    }
    let last_start = ev
        .sessions
        .iter()
        .filter(|x| x.app_id == game.app_id)
        .map(|x| x.start)
        .max();
    let changed_since_start: Vec<String> = ev
        .tries
        .tries
        .iter()
        .filter(|t| {
            t.off_at.is_none() && t.on().is_some_and(|on| last_start.is_none_or(|s| on > s))
        })
        .map(|t| t.label.clone())
        .collect();
    let summary = summary(&ev, &suggestions);
    let (gpu, driver) = crate::outreach::gpu_and_driver();
    // "Share that this worked" once a fix has really proved itself: "Works with a fix", or the
    // player confirmed it.
    let prog = crate::progress::progress(&ev, ev.now());
    let proven = |s: &Suggestion| {
        let fixed = s.fix.as_ref();
        fixed.is_some_and(|f| {
            ev.fixes
                .fixes
                .iter()
                .any(|x| x.id == f.id && x.verdict == Some(true))
        }) || (prog.stage == crate::progress::Stage::WorksWithFix
            && fixed.is_some_and(|f| prog.headline.contains(&f.label)))
    };
    let share_urls = suggestions
        .iter()
        .filter(|s| s.status == Status::Worked && proven(s))
        .map(|s| {
            (
                s.id.clone(),
                crate::outreach::share_fix_url(&ev, s, driver.as_deref(), gpu.as_deref()),
            )
        })
        .collect();
    // Its Linux version: no Proton. Set to CachyPlay in Steam: say so, with the Proton it runs on
    // next.
    let last_tool = ev
        .native_linux
        .as_ref()
        .map(|_| "Linux version".to_string())
        .or_else(|| {
            crate::compattool::running(ctx, &game.app_id)
                .map(|p| format!("CachyPlay tool, running {p}"))
        })
        .or_else(|| {
            ev.sessions
                .iter()
                .rev()
                .find(|s| s.app_id == game.app_id)
                .and_then(|s| s.tool.as_deref().map(crate::compat::friendly))
        });
    Insights {
        by_itself: super::proton::works_by_itself(&ev),
        changed_at_once: changed_at_once(&ev),
        in_game: ev
            .notes
            .in_game
            .last()
            .map(|g| g.text.clone())
            .unwrap_or_default(),
        proton_line: proton_line(ctx, &ev),
        players: players_found(&ev),
        players_read_up_to: crate::knownfixes::day(crate::knownfixes::read_up_to()),
        engine: engine_tag(
            ev.engine,
            crate::engine::found(&game.install_dir).version,
            ev.unity.as_ref(),
        ),
        performance: perf_view(ctx, &ev),
        developer_report: crate::outreach::developer_report(&ev, driver.as_deref(), gpu.as_deref()),
        discussions_url: crate::outreach::discussions_url(&game.app_id),
        this_setup: crate::insights::WorkingGame {
            app_id: game.app_id.clone(),
            name: game.name.clone(),
            minutes: 0,
            tool: last_tool,
            launch_options: ev.user_options.clone(),
        },
        this_graphics: ev.unity.as_ref().and_then(|u| u.graphics.clone()),
        crashed_protons: super::proton::crashed_on(&ev)
            .into_iter()
            .map(|(f, n)| {
                // By the installed tool's internal name, which is what Switch passes.
                let name = ev
                    .tools
                    .iter()
                    .find(|t| {
                        super::proton::same_tool(&t.folder, &f)
                            || super::proton::same_tool(&t.name, &f)
                    })
                    .map(|t| t.name.clone())
                    .unwrap_or(f);
                (name, n)
            })
            .collect(),
        working: ev.working.clone(),
        anti_cheat: ev.anti_cheat.clone(),
        share_urls,
        kept_prefixes: crate::prefix::kept(game).len(),
        kept_size: {
            let k: u64 = crate::prefix::all_kept(std::slice::from_ref(&game.library))
                .iter()
                .filter(|x| x.1 == game.app_id)
                .map(|x| x.2)
                .sum();
            (k > 0).then(|| crate::prefix::human_size(k))
        },
        has_prefix: ctx.steam.compatdata(game).is_some(),
        find_cause: crate::triage::find_cause(
            &ev,
            &suggestions,
            prog.fix_label
                .as_deref()
                .filter(|_| prog.testing_a_change()),
        ),
        layers: ev
            .layers
            .iter()
            .map(|l| LayerInfo {
                name: l.name.clone(),
                what: vklayers::friendly(l),
                active: l.active,
                trusted: l.trusted,
            })
            .collect(),
        nvidia_report: suggestions
            .iter()
            .any(|s| s.id == "report_nvidia")
            .then(|| {
                crate::triage::nvidia_report(
                    &ev,
                    driver.as_deref(),
                    gpu.as_deref(),
                    &crate::triage::ruled_out(&ev, &suggestions),
                )
            }),
        shader_cache_aside: crate::shadercache::has_aside(game),
        proton_pick: proton_pick(ctx, game, &ev),
        applied,
        changed_since_start,
        progress: crate::progress::progress(&ev, ev.now()),
        timeline: crate::progress::timeline(&ev, ev.now(), 10),
        summary,
        suggestions,
    }
}

/// The Proton the game is set to now, for people, with its exact build: "Proton 10.0-4",
/// "Steam's default (Proton Experimental)", "CachyPlay's tool, running GE-Proton11-19".
pub fn set_to(ctx: &crate::manage::Ctx, ev: &Evidence) -> String {
    if ev.native_linux.is_some() {
        return "the game's Linux version".into();
    }
    let shown = |name: &str| match ev.tools.iter().find(|t| {
        super::proton::same_tool(&t.name, name) || super::proton::same_tool(&t.folder, name)
    }) {
        Some(t) => ev.builds.exact(&t.folder, ev.now()),
        None => format!("{} (not installed)", crate::compat::friendly(name)),
    };
    if let Some(p) = crate::compattool::running(ctx, &ev.app_id) {
        return format!("CachyPlay's tool, running {p}");
    }
    match ctx.steam.compat_tool(&ev.app_id) {
        Some(n) => shown(&n),
        // "0" is Steam's own choice for every game without one.
        None => match ctx.steam.compat_mapping().get("0") {
            Some(n) if !crate::launchers::is_other(&ev.app_id) => {
                format!("Steam's default ({})", shown(n))
            }
            _ => "Steam's default".into(),
        },
    }
}

/// See [`Insights::changed_at_once`]. Only in a game that crashed or froze in the last 30 days.
fn changed_at_once(ev: &Evidence) -> Vec<String> {
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let runs = ev.runs(&all);
    let month = ev.now() - crate::clock::days(30);
    let trouble = runs
        .iter()
        .any(|r| r.outcome == history::Outcome::Crashed && r.session.start > month);
    let Some(last) = runs.last().filter(|_| trouble) else {
        return vec![];
    };
    let since = crate::progress::changed_between(ev, last.session.start, None);
    if since.len() > 1 {
        since
    } else {
        vec![]
    }
}

/// The Proton the newest start ran on, with the build it was then.
pub fn last_ran(ev: &Evidence) -> Option<String> {
    let s = ev
        .sessions
        .iter()
        .rev()
        .find(|s| s.app_id == ev.app_id && s.tool.is_some())?;
    Some(ev.builds.exact(s.tool.as_deref()?, s.start))
}

/// "Set to: Proton 10.0-4 · Last start: proton-cachyos-slr (11.0-20261015)".
fn proton_line(ctx: &crate::manage::Ctx, ev: &Evidence) -> String {
    let set = set_to(ctx, ev);
    match last_ran(ev) {
        _ if ev.native_linux.is_some() => "Linux version".into(),
        Some(last) if last == set => format!("Runs on {set}"),
        Some(last) => format!("Set to: {set} · Last start: {last}"),
        None => format!("Set to: {set}"),
    }
}

/// What other players found for this game, with where each stands here.
pub fn players_found(ev: &Evidence) -> Vec<crate::knownfixes::Shown> {
    let all: Vec<&CrashEvent> = ev.events.iter().collect();
    let runs = ev.runs(&all);
    ev.known()
        .into_iter()
        .map(|k| {
            let state = match k.kind.as_str() {
                "proton" => {
                    let on: Vec<_> = runs
                        .iter()
                        .filter(|r| {
                            r.session
                                .tool
                                .as_deref()
                                .is_some_and(|t| super::proton::same_tool(t, &k.tool))
                        })
                        .collect();
                    let last = on.iter().rfind(|r| r.session.end.is_some());
                    match last.map(|r| r.outcome) {
                        Some(history::Outcome::Crashed) => "crashed here",
                        Some(history::Outcome::Played) => "ran well here",
                        Some(_) => "tried",
                        None => "not tried",
                    }
                }
                "setting" => {
                    let on = ev.fixes.fixes.iter().any(|f| f.id == k.id());
                    match ev.status_of(&k.id()) {
                        Status::Worked => "works here",
                        Status::DidntHelp => "ruled out here",
                        _ if on || ev.user_options.contains(&k.set) => "in use",
                        _ => "not tried",
                    }
                }
                _ => "",
            };
            crate::knownfixes::Shown {
                title: k.title(),
                counted: k.counted(),
                text: if k.kind == "tip" {
                    String::new()
                } else {
                    k.text.clone()
                },
                state,
            }
        })
        .collect()
}

/// What reading a game's page used to write, done where things change instead: after a start,
/// before and after a fix changes, and when the installed Protons change. Fixes CachyPlay saw
/// fail stay ruled out after Undo, graphics driver crashes are kept past two restarts, recordings
/// get their summaries saved, and a game
/// set to CachyPlay in Steam has its first-pick Proton ready. Reading a page ([`insights`]) writes
/// nothing.
pub fn settle(ctx: &crate::manage::Ctx, game: &crate::steam::Game) {
    let logs = crate::evidence::kernel_logs();
    crate::evidence::keep_crash_history(&ctx.paths, &logs);
    crate::perf::keep_summaries(&ctx.paths, &game.app_id);
    let ev = gather(ctx, game, &logs);
    let suggestions = suggest(&ev);
    for (id, title, why) in failed_fixes(&ev, &suggestions) {
        let _ = crate::tries::rule_out(&ctx.paths, &game.app_id, &id, &title, &why);
    }
    crate::protonbuilds::record(&ctx.paths, &ev.tools);
    if crate::compat::via_cachyplay(ctx, &game.app_id) {
        keep_avoided(ctx, &ev);
        if let Some(pick) = proton_pick(ctx, game, &ev) {
            let _ = crate::compattool::set_first_pick(&ctx.paths, &game.app_id, &pick.tool);
        }
    }
}

/// A game set to CachyPlay in Steam: its first start avoids the Protons it crashed on. After that
/// it stays on the Proton it ran on (compattool::resolve).
fn keep_avoided(ctx: &crate::manage::Ctx, ev: &Evidence) {
    let crashed: Vec<String> = super::proton::crashed_on(ev)
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    let _ = crate::compattool::set_avoid(&ctx.paths, &ev.app_id, &crashed);
}

/// The first-pick Proton for a game set to CachyPlay in Steam that has none yet, worked out just
/// before it starts: only that, and quickly (no kernel log, no recordings). The rest of
/// [`settle`] happens after the game closes.
pub fn settle_first_pick(ctx: &crate::manage::Ctx, game: &crate::steam::Game) {
    if crate::compattool::first_pick(&ctx.paths, &game.app_id).is_some() {
        return;
    }
    let ev = super::summary::gather_quick(ctx, game);
    keep_avoided(ctx, &ev);
    if let Some(pick) = proton_pick(ctx, game, &ev) {
        let _ = crate::compattool::set_first_pick(&ctx.paths, &game.app_id, &pick.tool);
    }
}

/// [`settle`] for every game set to CachyPlay in Steam: their first-pick Proton, after the
/// installed Protons change.
pub fn settle_cachyplay_games(ctx: &crate::manage::Ctx) {
    for g in ctx.steam.games() {
        if crate::compat::via_cachyplay(ctx, &g.app_id) {
            settle(ctx, &g);
        }
    }
}

/// The one-click fixes that were on when the game crashed: (id, title, why), to keep ruled out.
pub(super) fn failed_fixes(
    ev: &Evidence,
    suggestions: &[Suggestion],
) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for s in suggestions
        .iter()
        .filter(|s| s.status == Status::DidntHelp && !s.try_again)
    {
        let active = ev
            .fixes
            .fixes
            .iter()
            .find(|f| Some(&f.id) == s.fix.as_ref().map(|x| &x.id));
        if let Some(f) = active {
            // The outcome, not the reason it was suggested: when it crashed with it on.
            let on = crate::clock::wall(&f.applied_at);
            let crash = ev
                .game_events()
                .iter()
                .map(|e| e.at)
                .filter(|t| on.is_none_or(|o| *t > o))
                .min();
            let why = match crash {
                Some(c) => format!(
                    "The game crashed with it on ({}), so it didn't help.",
                    c.strftime("%b %-d, %H:%M")
                ),
                None => "It crashed again with this on.".into(),
            };
            out.push((s.id.clone(), s.title.clone(), why));
        }
    }
    out
}

/// The Proton suggestion for a game that hasn't shown which works yet: not played, or never run
/// long and clean. [`settle`] keeps it as the first pick for games set to CachyPlay in Steam.
fn proton_pick(
    ctx: &crate::manage::Ctx,
    game: &crate::steam::Game,
    ev: &Evidence,
) -> Option<crate::protonpick::ProtonPick> {
    if ev.native_linux.is_some() {
        return None;
    }
    let prog = crate::progress::progress(ev, ev.now());
    let settled = prog.played
        && matches!(
            prog.stage,
            crate::progress::Stage::RunsFine | crate::progress::Stage::WorksWithFix
        );
    // One change at a time: no other Proton while a change is being tested. The very first start
    // still gets one, and so does CachyPlay's own tool until it has picked (it runs the game on it).
    let undecided = crate::compat::via_cachyplay(ctx, &game.app_id)
        && crate::compattool::first_pick(&ctx.paths, &game.app_id).is_none();
    if prog.played && prog.testing_a_change() && !undecided {
        return None;
    }
    // It runs well on a Proton after failing on others: nothing to switch, even while that's still
    // being confirmed.
    if settled || super::proton::settled_on_a_good_one(ev, &super::proton::crashed_on(ev)) {
        return None;
    }
    let engine = crate::engine::detect_at(&game.install_dir, &game.build_id);
    let similar: Vec<(String, i64, String)> = ev
        .working
        .iter()
        .filter(|w| w.minutes >= 30)
        .filter_map(|w| {
            let tool = w.tool.clone()?;
            let other = ctx.steam.find_game(&w.app_id)?;
            (engine != crate::engine::Engine::default()
                && crate::engine::detect_at(&other.install_dir, &other.build_id) == engine)
                .then(|| (w.name.clone(), w.minutes, tool))
        })
        .take(3)
        .collect();
    let mut avoid = crate::compattool::avoid(&ctx.paths, &game.app_id);
    avoid.extend(super::proton::crashed_on(ev).into_iter().map(|(t, _)| t));
    let settings = crate::update::Settings::load_read_only(&ctx.paths);
    let pick = crate::protonpick::suggest(&crate::protonpick::Inputs {
        app_id: &game.app_id,
        install_dir: &game.install_dir,
        build_id: &game.build_id,
        tools: &ev.tools,
        avoid: &avoid,
        similar,
        protondb: settings
            .protondb
            .then(|| crate::protondb::cached_rating(&ctx.paths, &game.app_id))
            .flatten()
            .map(|r| r.tier),
    })?;
    Some(pick)
}

/// Apply a suggestion's one-click fix. CachyPlay must be on for the game (fixes are applied by its
/// launch helper); if it's off, it is turned on first, which needs Steam closed.
pub fn apply_suggestion(
    ctx: &crate::manage::Ctx,
    game: &crate::steam::Game,
    id: &str,
    bin: Option<&std::path::Path>,
) -> anyhow::Result<String> {
    // A fix change: what CachyPlay saw fail so far is written down first.
    settle(ctx, game);
    let s = for_game(ctx, game)
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| anyhow::anyhow!("That suggestion no longer applies."))?;
    let fix = s.fix.ok_or_else(|| {
        anyhow::anyhow!("This suggestion has steps to follow, not a one-click fix.")
    })?;
    let mut turned_on = false;
    if !ctx.status(game).map(|st| st.applied).unwrap_or(false) {
        let bin =
            bin.ok_or_else(|| anyhow::anyhow!("Install CachyPlay first, then apply fixes."))?;
        ctx.apply(game, bin)
            .map_err(|e| anyhow::anyhow!("Fixes work through CachyPlay's launch helper, which needs to be turned on for this game first. {e:#}"))?;
        turned_on = true;
    }
    let label = fix.label.clone();
    crate::fixes::apply(&ctx.paths, &game.app_id, fix)?;
    Ok(if turned_on {
        format!(
            "Turned CachyPlay on for {} and applied \"{label}\". Start the game from {} to try it.",
            game.name,
            crate::launchers::launcher_name(&game.app_id)
        )
    } else {
        format!(
            "Applied \"{label}\" to {}. Start the game from {} to try it.",
            game.name,
            crate::launchers::launcher_name(&game.app_id)
        )
    })
}
