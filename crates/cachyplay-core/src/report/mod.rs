// SPDX-License-Identifier: GPL-3.0-or-later
//! The timestamped, privacy-scrubbed bug report bundle.

use crate::crashmatch;
use crate::diagnose;
use crate::evidence;
use crate::fsutil::read_capped;
use crate::manage::Ctx;
use crate::paths::Paths;
use crate::recipes::{cpu_level, gpu_vendors};
use crate::steam::Game;
use crate::sys::capture;
use crate::wrapper::recent_launches;
use anyhow::{Context, Result};
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

mod coverage;
pub mod details;
mod pc;
mod redact;
mod system;
#[cfg(test)]
mod tests;

pub use pc::*;
pub use redact::*;
pub use system::*;

const HEAD: usize = 500;
const TAIL: usize = 4000;
const TOOL_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Report {
    pub path: PathBuf,
    pub files: Vec<String>,
    /// The report's summary as saved (personal details already removed), for "Copy report".
    pub text: String,
    /// A short section for each place it may go ("05-for-nvidia.md", text), personal details
    /// removed, for "Copy the NVIDIA part" and the like.
    pub destinations: Vec<(String, String)>,
}

/// What the person typed in the Report a problem dialog, and what they chose to include.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct UserNote {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    /// Other games' names (otherwise "another game (1)").
    #[serde(default)]
    pub other_games: bool,
    /// Monitor model names.
    #[serde(default)]
    pub monitor_models: bool,
    /// The game's Proton log.
    #[serde(default = "yes")]
    pub proton_log: bool,
}

fn yes() -> bool {
    true
}

impl Default for UserNote {
    fn default() -> Self {
        UserNote {
            summary: String::new(),
            description: String::new(),
            other_games: false,
            monitor_models: false,
            proton_log: true,
        }
    }
}

/// The lines every report starts with (House Standard): app, version, channel, install type,
/// distro, desktop, Wayland/X11, kernel.
pub fn header(paths: &Paths) -> Vec<(&'static str, String)> {
    let read = |p: &str| fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let distro = read("/etc/os-release")
        .and_then(|t| {
            t.lines().find_map(|l| {
                l.strip_prefix("PRETTY_NAME=")
                    .map(|v| v.trim_matches('"').to_string())
            })
        })
        .unwrap_or_else(|| "unknown".into());
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let session = match env("XDG_SESSION_TYPE").as_deref() {
        Some("wayland") => "Wayland".to_string(),
        Some("x11") => "X11".to_string(),
        Some(other) => other.to_string(),
        None if env("WAYLAND_DISPLAY").is_some() => "Wayland".into(),
        None if env("DISPLAY").is_some() => "X11".into(),
        None => "unknown".into(),
    };
    let settings = crate::update::Settings::load_read_only(paths);
    let kind = match crate::update::install_kind(paths) {
        crate::update::InstallKind::User => "user install (~/.local/bin)",
        crate::update::InstallKind::Package => "package (AUR)",
        crate::update::InstallKind::NotInstalled => "not installed (running from a folder)",
    };
    vec![
        ("App", "CachyPlay".into()),
        ("Version", crate::VERSION.into()),
        ("Channel", format!("{:?}", settings.channel)),
        ("Install type", kind.into()),
        ("Distro", distro),
        (
            "Desktop",
            env("XDG_CURRENT_DESKTOP").unwrap_or_else(|| "unknown".into()),
        ),
        ("Session", session),
        (
            "Kernel",
            read("/proc/sys/kernel/osrelease").unwrap_or_else(|| "unknown".into()),
        ),
    ]
}

/// `header` as lines of text.
pub fn header_text(paths: &Paths) -> String {
    header(paths)
        .into_iter()
        .map(|(k, v)| format!("{k}: {v}\n"))
        .collect()
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct SavedReport {
    pub name: String,
    pub path: String,
    /// AppID from the file name, if the report was for a game.
    pub app_id: Option<String>,
    /// "YYYY-MM-DD HH:MM:SS" from the file name.
    pub created: String,
    pub size_kb: u64,
}

/// Bug reports already saved in the report folder, newest first.
pub fn saved_reports(paths: &Paths) -> Vec<SavedReport> {
    let dir = paths.report_dir();
    let mut out: Vec<SavedReport> = fs::read_dir(&dir)
        .map(|rd| rd.flatten().collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stem = name
                .strip_prefix("cachyplay-bug-")?
                .strip_suffix(".zip")?
                .to_string();
            // stem: [<appid>-]YYYY-MM-DD_HH-MM-SS[-N]
            // The day_hour part (with '_') sits at index 2 for general reports, 3 for game reports.
            let parts: Vec<&str> = stem.split('-').collect();
            let (app_id, rest) = match parts.iter().position(|p| p.contains('_'))? {
                2 => (None, &parts[..]),
                3 if parts[0].chars().all(|c| c.is_ascii_digit()) => {
                    (Some(parts[0].to_string()), &parts[1..])
                }
                _ => return None,
            };
            if rest.len() < 5 {
                return None;
            }
            let (day, hour) = rest[2].split_once('_')?;
            let created = format!(
                "{}-{}-{} {}:{}:{}",
                rest[0], rest[1], day, hour, rest[3], rest[4]
            );
            Some(SavedReport {
                path: e.path().display().to_string(),
                size_kb: e.metadata().map(|m| m.len().div_ceil(1024)).unwrap_or(0),
                name,
                app_id,
                created,
            })
        })
        .collect();
    out.sort_by(|a, b| b.created.cmp(&a.created));
    out
}

/// File name for a report, using the time captured at the moment of the click.
pub fn file_name(app_id: Option<&str>, at: &jiff::ZonedDateTime) -> String {
    let stamp = at.strftime("%Y-%m-%d_%H-%M-%S");
    match app_id {
        Some(id) => format!("cachyplay-bug-{id}-{stamp}.zip"),
        None => format!("cachyplay-bug-{stamp}.zip"),
    }
}

pub fn create(paths: &Paths, ctx: Option<&Ctx>, game: Option<&Game>) -> Result<Report> {
    create_with(paths, ctx, game, None)
}

/// A report with what the person wrote in the Report a problem dialog at the top.
pub fn create_with(
    paths: &Paths,
    ctx: Option<&Ctx>,
    game: Option<&Game>,
    note: Option<&UserNote>,
) -> Result<Report> {
    let clicked = crate::clock::now();
    let now = clicked.datetime();
    let dir = paths.report_dir();

    let logs = evidence::kernel_logs();
    // Display errors (NVIDIA Xid 56) come from the part of the card that drives the screens, often
    // when a monitor wakes or changes mode: listed on their own, not counted as game crashes.
    let (display_errors, events): (Vec<_>, Vec<_>) = evidence::crash_events(paths, ctx, &logs, now)
        .into_iter()
        .partition(crashmatch::display_only);
    let (journal_now, journal_prev) = (logs.this_boot.clone(), logs.previous_boot.clone());

    // A general report names the game that crashed most recently, if we can tell.
    let general = game.is_none();
    let auto_game: Option<Game> = match (game, ctx) {
        (None, Some(c)) => events
            .iter()
            .find_map(|e| e.app_id.as_ref())
            .and_then(|id| c.steam.find_game(id)),
        _ => None,
    };
    let game = game.or(auto_game.as_ref());
    let game_name = |app_id: &str| -> String {
        ctx.and_then(|c| c.steam.find_game(app_id))
            .map(|g| g.name)
            .unwrap_or_else(|| format!("AppID {app_id}"))
    };

    let mut name = file_name(game.map(|g| g.app_id.as_str()), &clicked);
    let base = name.trim_end_matches(".zip").to_string();
    let mut n = 2;
    while dir.join(&name).exists() {
        name = format!("{base}-{n}.zip");
        n += 1;
    }
    let choices = note.cloned().unwrap_or_default();
    // The reported game and every game with a GPU crash here are part of the problem, so they
    // keep their names; other games become "another game (1)" unless the person chose otherwise.
    let mut named: Vec<&str> = events.iter().filter_map(|e| e.app_id.as_deref()).collect();
    named.extend(game.map(|g| g.app_id.as_str()));
    let redact = Redactor::with_choices(paths, ctx, &named, &choices);
    let mut files: Vec<(String, String)> = Vec::new();

    let launches = game
        .map(|g| recent_launches(paths, &g.app_id, 5))
        .unwrap_or_default();
    let sessions_all = ctx.map(|c| c.sessions()).unwrap_or_default();
    let last_start = game.and_then(|g| {
        sessions_all
            .iter()
            .filter(|x| x.app_id == g.app_id)
            .map(|x| x.start)
            .max()
    });
    // A Proton log older than the game's latest start is from an earlier run: say so.
    let mut proton_note: Option<String> = None;
    let proton_log = game.and_then(|g| {
        let (path, written) = crate::evidence::proton_log(paths, &g.app_id)?;
        let text = crate::fsutil::read_capped_keep(&path, HEAD, TAIL, crate::fsutil::IMPORTANT_LOG_LINE)?;
        let tool = text
            .lines()
            .find_map(|l| l.strip_prefix("Proton: "))
            .map(|t| t.split_whitespace().last().unwrap_or(t).to_string());
        if let Some(st) = last_start.filter(|st| written < *st - crate::clock::secs(5)) {
            let n = format!(
                "This Proton log is from an earlier start (written {}{}), not the latest start ({}).",
                written.strftime("%b %-d %H:%M"),
                tool.as_deref().map(|t| format!(", {t}")).unwrap_or_default(),
                st.strftime("%b %-d %H:%M")
            );
            proton_note = Some(n.clone());
            Some(format!("# NOTE: {n}\n{text}"))
        } else {
            Some(text)
        }
    });
    let unity_logs: Vec<(String, String)> = match (game, ctx) {
        (Some(g), Some(c)) => c
            .steam
            .unity_logs(g)
            .iter()
            .filter_map(|p| {
                Some((
                    p.file_name()?.to_string_lossy().into_owned(),
                    read_capped(p, 300, 3000)?,
                ))
            })
            .collect(),
        _ => vec![],
    };
    let mut findings = Vec::new();
    for text in proton_log.iter().chain(unity_logs.iter().map(|(_, t)| t)) {
        findings.extend(diagnose::scan(text));
    }

    // ---------- 00-summary.md ----------
    let mut s = String::new();
    s.push_str("# CachyPlay bug report\n\n");
    match game {
        Some(g) => {
            s.push_str(&match crate::launchers::store_of(&g.app_id) {
                crate::launchers::Store::Steam => {
                    format!("**Game: {} (AppID {})**", g.name, g.app_id)
                }
                crate::launchers::Store::Heroic => format!(
                    "**Game: {} (Heroic, {})**",
                    g.name,
                    g.app_id.trim_start_matches(crate::launchers::HEROIC)
                ),
                crate::launchers::Store::Lutris => format!(
                    "**Game: {} (Lutris, {})**",
                    g.name,
                    g.app_id.trim_start_matches(crate::launchers::LUTRIS)
                ),
            });
            if auto_game.is_some() {
                s.push_str(
                    " — picked automatically: it's the game with the most recent GPU crash.",
                );
            }
            s.push('\n');
            if let Some(local) = g.last_updated.and_then(crate::clock::from_unix) {
                let ago = clicked
                    .timestamp()
                    .duration_since(local.timestamp())
                    .as_secs()
                    .max(0) as u64;
                let same_day = local.date() == clicked.date();
                s.push_str(&format!(
                    "- Game last updated by Steam: {} ({}{} before this report), build {}\n",
                    local.strftime("%Y-%m-%d %H:%M"),
                    if same_day && ago < 86_400 {
                        "today, "
                    } else {
                        ""
                    },
                    before(ago),
                    g.build_id
                ));
            }
            let found = crate::engine::found(&g.install_dir);
            if found.engine != crate::engine::Engine::Unknown {
                s.push_str(&format!(
                    "- Engine: {}{} (from the game's files)\n",
                    found.engine.name(),
                    found.version.map(|v| format!(" {v}")).unwrap_or_default()
                ));
            }
            if let Some(st) = ctx.and_then(|c| c.status(g).ok()).filter(|st| st.applied) {
                s.push_str(match crate::launchers::store_of(&g.app_id) {
                    crate::launchers::Store::Heroic => "- CachyPlay is on through Heroic's wrapper setting for the game\n",
                    crate::launchers::Store::Lutris => "- CachyPlay is on through Lutris's command prefix for the game\n",
                    _ if st.via_compat_tool => "- CachyPlay is on as the Steam compatibility tool (set in the game's Properties → Compatibility)\n",
                    _ => "- CachyPlay is on through the game's launch options\n",
                });
            }
            if let Some(c) = ctx {
                let forced = c.steam.compat_tool(&g.app_id);
                let other = crate::launchers::find(&c.steam.home, &g.app_id);
                let native = match &other {
                    Some(o) => o.linux.then(|| "the game's Linux version".to_string()),
                    None => crate::native::runs_natively(forced.as_deref(), &g.install_dir),
                };
                let runs = match (forced, c.steam.compatdata(g)) {
                    // Heroic and Lutris: the launcher, and the Wine or Proton it uses.
                    _ if native.is_none() && other.is_some() => {
                        let o = other.as_ref().expect("checked");
                        let launcher = if o.store == crate::launchers::Store::Heroic { "Heroic" } else { "Lutris" };
                        match crate::launchers::tool(o) {
                            Some(t) => format!("{launcher}, with {}", crate::compat::friendly(&t)),
                            None => format!("{launcher}, with its default Wine or Proton"),
                        }
                    }
                    // Its Linux version: a Proton folder can be left over from an earlier start.
                    _ if native.is_some() => native.clone().unwrap_or_default(),
                    (Some(tool), _) if tool == crate::compattool::NAME => {
                        match crate::compattool::running(c, &g.app_id) {
                            Some(p) => format!("CachyPlay (Steam compatibility tool), running {p}"),
                            None => "CachyPlay (Steam compatibility tool), but no Proton is installed for it to run".into(),
                        }
                    }
                    (Some(tool), _) => format!(
                        "Proton, forced in Steam: {}",
                        crate::compat::friendly(&tool)
                    ),
                    (None, Some(_)) => "Proton (Steam's default)".to_string(),
                    (None, None) => "no Proton prefix found (runs natively, or hasn't been started with Proton yet)".to_string(),
                };
                s.push_str(&format!("- Runs with: {runs}\n"));
                if let (Some(tool), Some(at)) = (
                    crate::compat::switched_to(c, &g.app_id),
                    crate::compat::switched_at(c, &g.app_id),
                ) {
                    s.push_str(&format!(
                        "- Proton switched by CachyPlay to {} on {} (Undo puts the previous one back)\n",
                        crate::compat::friendly(&tool),
                        at.strftime("%Y-%m-%d %H:%M")
                    ));
                }
            }
            // Changes that haven't happened yet because Steam is open.
            for a in crate::live::queue(paths)
                .iter()
                .filter(|a| a.app_id() == g.app_id)
            {
                s.push_str(&format!(
                    "- Waiting for Steam to close: {}\n",
                    a.describe(&g.name)
                ));
            }
            match launches.first() {
                Some(l) if l.running => {
                    // CachyPlay's record wasn't finished; Steam's log may know how it ended.
                    let at = crate::clock::wall(&l.started_at);
                    let steam_end = at.and_then(|t| {
                        sessions_all
                            .iter()
                            .find(|x| {
                                x.app_id == g.app_id
                                    && crate::clock::between(t, x.start).as_secs().abs() <= 15
                            })
                            .and_then(|x| {
                                x.end.map(|e| crate::clock::between(x.start, e).as_secs())
                            })
                    });
                    s.push_str(&match steam_end {
                        Some(secs) => format!(
                            "- Last start through CachyPlay: {}, ran {} (from Steam's log; CachyPlay's own record of it wasn't finished)\n",
                            at.map(|t| t.strftime("%Y-%m-%d %H:%M").to_string()).unwrap_or_else(|| l.started_at.clone()),
                            crate::history::duration_text(crate::clock::secs(secs))
                        ),
                        None => format!(
                            "- CachyPlay is on. The last start began at {} and is still running, or hung (for example after a GPU crash).\n",
                            l.started_at
                        ),
                    });
                }
                Some(l) => {
                    let at = crate::clock::wall(&l.started_at);
                    let newer = at
                        .map(|t| {
                            sessions_all
                                .iter()
                                .filter(|x| {
                                    x.app_id == g.app_id && x.start > t + crate::clock::secs(10)
                                })
                                .count()
                        })
                        .unwrap_or(0);
                    // A graphics crash in that start: say when, so "exit code 0" doesn't read as
                    // "it ran fine" (a hung game is often closed normally afterwards).
                    let crash_after = at.and_then(|t| {
                        events
                            .iter()
                            .filter(|e| e.app_id.as_deref() == Some(g.app_id.as_str()))
                            .map(|e| crate::clock::between(t, e.at).as_secs())
                            .filter(|d| *d >= 0 && (*d as f64) <= l.runtime_secs + 60.0)
                            .min()
                    });
                    s.push_str(&format!(
                        "- Last start through CachyPlay: {}, ran {}{}, {}{}{}\n",
                        at.map(|t| t.strftime("%Y-%m-%d %H:%M").to_string())
                            .unwrap_or_else(|| l.started_at.clone()),
                        crate::history::duration_text(crate::clock::secs(
                            l.runtime_secs.round() as i64
                        )),
                        crash_after
                            .map(|c| format!(
                                " (graphics crash after {}; the game closed afterwards)",
                                crate::history::duration_text(crate::clock::secs(c))
                            ))
                            .unwrap_or_default(),
                        match (l.exit_code, l.signal) {
                            (Some(c), _) => format!("exit code {c}"),
                            (None, Some(sig)) => format!("stopped by signal {sig}"),
                            _ => "exit status unknown".into(),
                        },
                        if l.failed { " (FAILED)" } else { "" },
                        match newer {
                            0 => String::new(),
                            1 => ". The 1 newer start ran without CachyPlay".into(),
                            n => format!(". The {n} newer starts ran without CachyPlay"),
                        }
                    ));
                }
                None if ctx.is_some_and(|c| c.status(g).is_ok_and(|st| st.applied)) => {
                    let c = ctx.expect("checked above");
                    let ev = crate::advice::gather(c, g, &logs);
                    s.push_str(&match crate::progress::started_before_on(&ev) {
                        Some(why) => format!("- CachyPlay is on for this game. {why}\n"),
                        None => {
                            "- CachyPlay is on for this game, but it hasn't been started since.\n"
                                .into()
                        }
                    });
                }
                // "CachyPlay is off for this game right now" below says it.
                None => {}
            }
            if let Some(c) = ctx {
                if let Ok(st) = c.status(g) {
                    if !st.applied {
                        s.push_str(if st.edited_since {
                            "- CachyPlay is OFF for this game right now: its part of the launch options was replaced in Steam.\n"
                        } else {
                            "- CachyPlay is off for this game right now.\n"
                        });
                    }
                }
                let ev = crate::advice::gather(c, g, &logs);
                let p = crate::progress::progress(&ev, ev.now());
                s.push_str(&format!("\n## Status\n\n**{}**\n", p.headline));
                if let Some(d) = &p.detail {
                    s.push_str(&format!("\n{d}\n"));
                }
                // How long a clean run is only matters while something is being tested.
                let testing = matches!(
                    p.stage,
                    crate::progress::Stage::NotWorking
                        | crate::progress::Stage::Testing
                        | crate::progress::Stage::SeemsToWork
                );
                // The line above often says what a clean run is already.
                if !testing
                    || p.detail
                        .as_deref()
                        .is_some_and(|d| d.contains(&p.needed_text))
                {
                } else {
                    s.push_str(&format!(
                        "- A clean run is {}{}.\n",
                        p.needed_text,
                        if p.online_only {
                            ", online (the problem only happens online)"
                        } else {
                            ""
                        }
                    ));
                }
                if matches!(
                    p.stage,
                    crate::progress::Stage::Testing
                        | crate::progress::Stage::SeemsToWork
                        | crate::progress::Stage::WorksWithFix
                ) {
                    // Confirmed already (by runs, or by enough play in all): say how, so the
                    // count doesn't read as "not yet".
                    let enough = p.clean_runs >= crate::progress::RUNS_FOR_WORKS;
                    s.push_str(&if p.stage == crate::progress::Stage::WorksWithFix && !enough {
                        format!(
                            "- Clean runs since the last change: {} (confirmed by play time: {} in all, more than {} clean runs would take)\n",
                            p.clean_runs,
                            crate::progress::mins_text(p.clean_secs),
                            crate::progress::RUNS_FOR_WORKS
                        )
                    } else {
                        format!(
                            "- Clean runs since the last change: {} ({} needed to call it working)\n",
                            p.clean_runs,
                            crate::progress::RUNS_FOR_WORKS
                        )
                    });
                }
                if let Some(t) = driver_timeline(&ev) {
                    s.push_str(&format!("- {t}\n"));
                }
                let items = crate::progress::timeline(&ev, ev.now(), 12);
                if !items.is_empty() {
                    s.push_str("\n## Recent starts (newest first, from Steam's log)\n\n");
                    for it in &items {
                        match it {
                            crate::progress::Item::Run(r) => {
                                let mut bits: Vec<String> = Vec::new();
                                if let Some(t) = &r.tool {
                                    bits.push(crate::compat::friendly(t));
                                }
                                if let Some(g) = &r.graphics {
                                    bits.push(g.clone());
                                }
                                bits.push(if r.through_cachyplay {
                                    if r.applied.is_empty() {
                                        "CachyPlay on".into()
                                    } else {
                                        format!("CachyPlay: {}", r.applied.join("; "))
                                    }
                                } else {
                                    "CachyPlay off".into()
                                });
                                if !r.steam_options.is_empty() {
                                    bits.push(format!("Steam: {}", r.steam_options.join(" ")));
                                }
                                if let Some(gpu) = &r.gpu {
                                    bits.push(format!("on {gpu}"));
                                }
                                if let Some(n) = r.note.as_ref().and_then(|n| n.describe()) {
                                    let online = match r.note.as_ref().and_then(|n| n.online) {
                                        Some(true) => ", online",
                                        Some(false) => ", offline",
                                        None => "",
                                    };
                                    bits.push(format!("{n}{online}"));
                                }
                                if let Some(said) = r
                                    .note
                                    .as_ref()
                                    .map(|n| n.said.trim())
                                    .filter(|x| !x.is_empty())
                                {
                                    bits.push(format!("you saw: \"{said}\""));
                                }
                                if let Some(k) = &r.kernel {
                                    bits.push(format!("kernel {k}"));
                                }
                                if let Some(cn) = &r.counts {
                                    bits.push(cn.clone());
                                }
                                s.push_str(&format!(
                                    "- {}: {} ({})\n",
                                    r.start.replace('T', " "),
                                    r.text,
                                    bits.join(" · ")
                                ));
                            }
                            crate::progress::Item::Event { at, text, .. } => {
                                s.push_str(&format!(
                                    "- {}: (change) {text}\n",
                                    at.replace('T', " ")
                                ));
                            }
                        }
                    }
                }
            }
        }
        None => s.push_str("General report (not tied to one game).\n"),
    }

    s.push_str("\n## GPU crashes (newest first)\n\n");
    if events.is_empty() {
        s.push_str(&format!(
            "No graphics driver crashes in the last {} days (CachyPlay remembers them across restarts).\n",
            crate::evidence::CRASH_HISTORY_DAYS
        ));
    }
    // This game's crashes first; other programs' after, under their own heading.
    let write_event = |s: &mut String, e: &crashmatch::CrashEvent| {
        let who = match &e.app_id {
            Some(id) => game_name(id),
            None => {
                match e.faults[0]
                    .process
                    .as_deref()
                    .filter(|p| !p.is_empty() && !matches!(*p, "?" | "<unknown>"))
                {
                    Some(p) if crashmatch::is_shader_precompiler(p) => {
                        "Steam's shader pre-compiler (fossilize_replay), not a game".to_string()
                    }
                    Some(p) => format!("unknown game (process \"{p}\")"),
                    None => "no program named in the log".to_string(),
                }
            }
        };
        s.push_str(&format!(
            "- **{}: {}**\n",
            e.at.strftime("%Y-%m-%d %H:%M:%S"),
            who
        ));
        for f in &e.faults {
            let what = match f.xid {
                Some(x) => format!("NVIDIA Xid {x}: {}", crashmatch::xid_meaning(x)),
                None => format!("{} GPU fault", f.vendor.to_uppercase()),
            };
            let offset = crate::clock::between(e.at, f.at).as_secs();
            let when = if offset > 0 {
                format!(" (+{offset}s)")
            } else {
                String::new()
            };
            s.push_str(&format!("  - {what}{when}\n"));
        }
    };
    let mine = |e: &&crashmatch::CrashEvent| {
        game.is_none_or(|g| e.app_id.as_deref() == Some(g.app_id.as_str()))
    };
    for e in events.iter().filter(mine).take(10) {
        write_event(&mut s, e);
    }
    if let Some(g) = game {
        let others: Vec<_> = events.iter().filter(|e| !mine(e)).take(10).collect();
        if !others.is_empty() {
            if !events.iter().any(|e| mine(&e)) {
                s.push_str(&format!("None for {}.\n", g.name));
            }
            s.push_str("\n### Other programs' GPU crashes (newest first)\n\n");
            for e in others {
                write_event(&mut s, e);
            }
        }
    }
    if !display_errors.is_empty() {
        s.push_str("\n## Display errors (newest first)\n\n");
        s.push_str("Errors from the part of the graphics card that drives the screens. They often happen when a monitor wakes, sleeps or changes mode, and aren't counted as game crashes.\n\n");
        for e in display_errors.iter().take(10) {
            let codes: Vec<String> = e
                .faults
                .iter()
                .filter_map(|f| f.xid)
                .map(|x| format!("NVIDIA Xid {x}"))
                .collect();
            s.push_str(&format!(
                "- {}: {}\n",
                e.at.strftime("%Y-%m-%d %H:%M:%S"),
                codes.join(", ")
            ));
        }
    }
    if crashmatch::several_programs_near(&events, &sessions_all) {
        s.push_str("\n**Several different games hit GPU driver errors.** That points to the graphics driver, a Vulkan add-on (layer) that every game loads, or GPU clocks/power, rather than one broken game.");
        // CachyPlay reads pacman's log itself: name the driver updates before the first of these
        // crashes instead of asking the reader to look.
        let first = events.iter().map(|e| e.at).min();
        let before: Vec<String> = crate::evidence::read_driver_updates()
            .into_iter()
            .filter(|u| {
                first.is_some_and(|f| {
                    u.at <= f && crate::clock::between(u.at, f) <= crate::clock::days(14)
                })
            })
            .filter(|u| {
                u.package.contains("nvidia")
                    || u.package.starts_with("linux")
                    || u.package.contains("mesa")
            })
            .map(|u| {
                format!(
                    "{} {} → {} ({})",
                    u.package,
                    u.from,
                    u.to,
                    u.at.strftime("%b %-d %H:%M")
                )
            })
            .collect();
        if before.is_empty() {
            s.push_str(
                " No driver or kernel update in the two weeks before the first of these crashes.\n",
            );
        } else {
            s.push_str(&format!(
                " Driver and kernel updates in the two weeks before the first of these crashes: {}.\n",
                before.join("; ")
            ));
        }
        // Which of them are already sorted out.
        if let Some(c) = ctx {
            let mut ids: Vec<&str> = events.iter().filter_map(|e| e.app_id.as_deref()).collect();
            ids.sort();
            ids.dedup();
            for id in ids {
                if let Some(gm) = c.steam.find_game(id) {
                    let ev = crate::advice::gather(c, &gm, &logs);
                    let p = crate::progress::progress(&ev, ev.now());
                    s.push_str(&format!("- {}: {}\n", gm.name, p.headline));
                }
            }
        }
        if let Some(g) = game.filter(|g| {
            !events
                .iter()
                .any(|e| e.app_id.as_deref() == Some(g.app_id.as_str()))
        }) {
            s.push_str(&format!(
                "\n{} itself has no GPU crashes in this list.\n",
                g.name
            ));
        }
    } else if let Some(e) = events.first() {
        let who = e
            .app_id
            .as_deref()
            .map(&game_name)
            .unwrap_or_else(|| "one program".into());
        let this = game.map(|g| e.app_id.as_deref() == Some(g.app_id.as_str()));
        match (this, game) {
            (Some(false), Some(g)) => s.push_str(&format!(
                "\nNone of these crashes are from {}. They're all from {who}, and are listed because they happened recently.\n",
                g.name
            )),
            _ => s.push_str(&format!(
                "\nAll graphics driver errors came from {who}. That points to {who} or how it uses the driver, not the whole system; check the driver timeline in the Status section too.\n"
            )),
        }
    }
    if let (Some(g), Some(c)) = (game, ctx) {
        if let Some((file, text)) = crate::gpulog::latest(&c.paths, &g.app_id) {
            let samples = crate::gpulog::parse(&text);
            let crash = events
                .iter()
                .filter(|e| e.app_id.as_deref() == Some(g.app_id.as_str()))
                .map(|e| e.at)
                .find(|t| {
                    samples.first().is_some_and(|f| *t >= f.at)
                        && samples
                            .last()
                            .is_some_and(|l| *t <= l.at + crate::clock::secs(10))
                });
            if let Some(d) = crate::gpulog::describe(&samples, crash) {
                s.push_str(&format!(
                    "\n## Graphics card during the last start\n\n{d} (from {}, attached)\n",
                    file.file_name()
                        .map(|f| f.to_string_lossy().into_owned())
                        .unwrap_or_default()
                ));
                files.push((
                    format!(
                        "logs/gpu-{}",
                        file.file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    ),
                    tail_lines(&text, 400),
                ));
            }
        }
    }
    let mut any_suggestions = false;
    if let (Some(g), Some(c)) = (game, ctx) {
        let ev = crate::advice::gather(c, g, &logs);
        let mut suggestions = crate::advice::suggest(&ev);
        // A game that works now: only what's in place (the window does the same).
        let works = matches!(
            crate::progress::progress(&ev, ev.now()).stage,
            crate::progress::Stage::WorksWithFix | crate::progress::Stage::RunsFine
        );
        // The ideas a working game doesn't need are listed at the end, not dropped: the report
        // shows everything CachyPlay was suggesting.
        let mut other_ideas: Vec<crate::advice::Suggestion> = Vec::new();
        let left_out = if works {
            let (keep, rest): (Vec<_>, Vec<_>) = suggestions
                .into_iter()
                .partition(|x| x.status != crate::advice::Status::New || x.in_steam);
            suggestions = keep;
            other_ideas = rest;
            other_ideas.len()
        } else {
            0
        };
        let prog = crate::progress::progress(&ev, ev.now());
        any_suggestions = !suggestions.is_empty() && !works;
        // A game that works: what's in place, then what was tried and undone, apart.
        let mut undone: Vec<crate::advice::Suggestion> = Vec::new();
        if works {
            let in_place = |sg: &crate::advice::Suggestion| {
                sg.in_steam
                    || ev
                        .fixes
                        .fixes
                        .iter()
                        .any(|f| f.id == sg.id || sg.fix.as_ref().is_some_and(|x| x.id == f.id))
                    || sg
                        .switch_tool
                        .as_ref()
                        .is_some_and(|t| ev.switched_tool.as_ref() == Some(&t.name))
            };
            let (keep, gone): (Vec<_>, Vec<_>) = suggestions.into_iter().partition(in_place);
            suggestions = keep;
            undone = gone;
        }
        if works && (left_out > 0 || !suggestions.is_empty() || !undone.is_empty()) {
            s.push_str("\n## Fixes in place\n\n");
            if suggestions.is_empty() {
                // The fix may be a Proton chosen in Steam rather than one of CachyPlay's settings.
                match (prog.fix_label.as_deref(), ev.forced_tool.as_deref()) {
                    (Some(_), Some(t)) => s.push_str(&format!(
                        "The Proton chosen in Steam for this game ({}). None of CachyPlay's settings are needed.\n\n",
                        crate::compat::friendly(t)
                    )),
                    _ => s.push_str("None: the game runs without CachyPlay's fixes.\n\n"),
                }
            }
            if left_out > 0 {
                s.push_str(&format!(
                    "The game works now, so CachyPlay's {left_out} other {} listed at the end, not in place.\n\n",
                    if left_out == 1 {
                        "idea is"
                    } else {
                        "ideas are"
                    }
                ));
            }
        }
        if !suggestions.is_empty() {
            if !works {
                s.push_str("\n## Suggested fixes (from CachyPlay's rules, in order)\n\n");
            }
            for (i, sg) in suggestions.iter().enumerate() {
                let state = match (&sg.status, sg.in_steam) {
                    (crate::advice::Status::Worked, true) => {
                        " — in your Steam launch options, and the game has run fine since"
                    }
                    (_, true) => " — in your Steam launch options, not played since",
                    (crate::advice::Status::New, _) => "",
                    (crate::advice::Status::Applied, _) => " — applied, not played since",
                    (crate::advice::Status::Worked, _) => {
                        " — applied, and the game has run fine since"
                    }
                    (crate::advice::Status::DidntHelp, _) => " — tried, but the game crashed again",
                };
                s.push_str(&format!("{}. **{}**{state}\n", i + 1, sg.title));
                for w in &sg.why {
                    s.push_str(&format!("   - {w}\n"));
                }
                if let Some(f) = sg.fix.as_ref().filter(|_| !sg.in_steam) {
                    let t: Vec<String> = f
                        .env
                        .iter()
                        .map(|(k, v)| {
                            if v.contains(char::is_whitespace) {
                                format!("`{k}=\"{v}\"`")
                            } else {
                                format!("`{k}={v}`")
                            }
                        })
                        .chain(f.args.iter().map(|a| format!("`{a}`")))
                        .collect();
                    // Tried and failed may have been the player's own try in Steam: say what the
                    // fix sets, not that CachyPlay applied it.
                    let how = match sg.status {
                        crate::advice::Status::New => "One-click fix in CachyPlay",
                        crate::advice::Status::DidntHelp => "What CachyPlay's one-click fix sets",
                        _ => "Applied by CachyPlay",
                    };
                    s.push_str(&format!(
                        "   - {how} (sets {} for this game only)\n",
                        and_list(&t)
                    ));
                }
                for st in &sg.steps {
                    s.push_str(&format!("   - Step: {st}\n"));
                }
            }
        }
        if !other_ideas.is_empty() {
            s.push_str("\n## Other ideas CachyPlay had (not needed while it works)\n\n");
            for sg in &other_ideas {
                let sure = match sg.confidence {
                    crate::advice::Confidence::Likely => "likely",
                    crate::advice::Confidence::Possible => "possible",
                    crate::advice::Confidence::Unsure => "a guess",
                };
                s.push_str(&format!(
                    "- **{}** ({sure}){}\n",
                    sg.title,
                    sg.why.first().map(|w| format!(": {w}")).unwrap_or_default()
                ));
            }
        }
        if !undone.is_empty() {
            s.push_str("\n## Tried and undone\n\n");
            for sg in &undone {
                let why = ev
                    .tries
                    .ruled_out(&sg.id)
                    .and_then(|t| t.ruled_out.clone())
                    .unwrap_or_else(|| "Undone.".into());
                s.push_str(&format!("- **{}**: {why}\n", sg.title));
            }
        }
    }
    if let (Some(_), Some(st)) = (game, last_start) {
        if let Some((file, text)) = crate::gpulog::latest_performance(paths, Some(st)) {
            if let Some(sum) = crate::gpulog::performance_summary(&text) {
                let name = file
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default();
                s.push_str(&format!("\n## Performance recording (last start)\n\n{sum} (MangoHud recording {name}, attached)\n"));
                files.push((format!("logs/performance-{name}"), tail_lines(&text, 3000)));
            }
        }
    }
    if let Some(n) = &proton_note {
        s.push_str(&format!("\n**Note:** {n} On the game's page, use \"Capture the details of the next crash\" and reproduce the problem once for a current one.\n"));
    }
    if proton_log.is_none() && game.is_some() && any_suggestions {
        s.push_str("\nNo Proton log found. For a fuller report: add `PROTON_LOG=1` at the start of the game's launch options in Steam, reproduce the problem once, then save a new report.\n");
    }

    if game.is_some() {
        s.push_str("\n## Matched patterns in the game's logs\n\n");
        if findings.is_empty() {
            s.push_str("None of the known patterns matched.\n");
        }
    }
    for f in &findings {
        let bucket = match f.bucket {
            diagnose::Bucket::LikelyDriver => "likely driver issue",
            diagnose::Bucket::GameOrProton => "game or Proton issue",
        };
        s.push_str(&format!(
            "- **{}** ({bucket}): {}\n  - Suggestion: {}\n",
            f.rule, f.diagnosis, f.suggestion
        ));
        for l in &f.lines {
            s.push_str(&format!("  - `{l}`\n"));
        }
    }
    let hints = hardware_hints(
        &[journal_prev.as_deref(), journal_now.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("\n"),
    );
    if !hints.is_empty() {
        s.push_str("\n## Hardware hints\n\n");
        for h in &hints {
            s.push_str(&format!("- {h}\n"));
        }
    }
    if general {
        s.push_str(&general_sections(paths, ctx));
    }
    // The standard header, and what the person wrote, go first.
    // When it was made comes first, right under the title.
    let mut top = format!(
        "Created: {}\n\n## About this report\n\n",
        clicked.strftime("%Y-%m-%d %H:%M:%S")
    );
    for (k, v) in header(paths) {
        top.push_str(&format!("- {k}: {v}\n"));
    }
    top.push_str(&pc_section(paths, ctx));
    // The detailed sections: the card and its driver, the screens and desktop, and the software
    // the game ran on. Read from named fields only (see details.rs).
    let src = details::Sources::system(paths);
    let smi = capture(
        "nvidia-smi",
        &[
            &format!("--query-gpu={}", details::NVIDIA_SMI_FIELDS),
            "--format=csv,noheader,nounits",
        ],
        TOOL_TIMEOUT,
    );
    let (hardware, card) = details::hardware_section(&src, smi.as_deref());
    let mut detail = String::new();
    // CachyPlay's own settings and records for the game, then CachyPlay itself and the PC check
    // (see coverage.rs: everything the window shows has a place here).
    if let (Some(g), Some(c)) = (game, ctx) {
        let gd = crate::library::detail(c, g, &crate::recipes::Facts::detect());
        let ins = crate::advice::insights(c, g);
        detail.push_str(&coverage::game_settings_section(c, g, &gd, &ins));
        detail.push_str(&pc_check_section(ctx));
    }
    detail.push_str(&coverage::cachyplay_section(paths));
    detail.push_str(&hardware);
    let wayland = std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v == "wayland");
    let screens = if wayland {
        capture("kscreen-doctor", &["-j"], TOOL_TIMEOUT)
            .map(|j| details::parse_kscreen(&j))
            .unwrap_or_default()
    } else {
        capture("xrandr", &["--current"], TOOL_TIMEOUT)
            .map(|t| details::parse_xrandr(&t))
            .unwrap_or_default()
    };
    let mut desktop = Vec::new();
    for (program, label) in [("plasmashell", "Plasma"), ("kwin_wayland", "KWin")] {
        if let Some(v) = capture(program, &["--version"], TOOL_TIMEOUT)
            .and_then(|v| v.split_whitespace().last().map(str::to_string))
        {
            desktop.push(format!("{label} {v}"));
        }
    }
    detail.push_str(&details::screens_section(
        &screens,
        &desktop,
        choices.monitor_models,
    ));
    let mut software: Vec<String> = Vec::new();
    let mut proton_used: Option<String> = None;
    let layers = proton_log
        .as_deref()
        .map(details::layer_versions)
        .unwrap_or_default();
    if let (Some(g), Some(c)) = (game, ctx) {
        let last = sessions_all
            .iter()
            .filter(|x| x.app_id == g.app_id)
            .max_by_key(|x| x.start);
        if let Some(t) = last.and_then(|x| x.tool.clone()) {
            let tools = crate::compat::installed(&c.steam.root, &c.steam.library_folders());
            let build = tools
                .iter()
                .find(|x| x.folder == t || x.name == t)
                .and_then(|x| details::proton_build(&x.path));
            let name = format!(
                "{}{}",
                crate::compat::friendly(&t),
                build.map(|b| format!(" (build {b})")).unwrap_or_default()
            );
            software.push(format!("Proton in the last start: {name}"));
            proton_used = Some(name);
        }
        // Versions only from a log of the latest start: an older log may be another Proton's.
        match (layers.is_empty(), proton_note.is_some()) {
            (true, _) => software.push("DXVK / VKD3D-Proton versions: not known (no Proton log from a recent start)".into()),
            (false, false) => software.push(format!("From the Proton log of this start: {}", layers.join(", "))),
            (false, true) => software.push(
                "DXVK / VKD3D-Proton versions for this start: not known (the only Proton log is from an earlier start, possibly another Proton)".into(),
            ),
        }
        if let Some(v) = details::steam_client(&c.steam.root) {
            software.push(format!("Steam client build: {v}"));
        }
        if let Some(l) = launches
            .iter()
            .max_by(|a, b| a.started_at.cmp(&b.started_at))
        {
            if !l.settings.is_empty() {
                let opts = c.status(g).map(|st| st.user_options).unwrap_or_default();
                let (steam, ours) = details::split_received(&l.settings, &opts);
                software.push(if ours.is_empty() {
                    "What the game received in its last start from CachyPlay and its launch options: nothing".to_string()
                } else {
                    format!("What the game received in its last start from CachyPlay and its launch options: `{}`", ours.join(" "))
                });
                if !steam.is_empty() {
                    software.push(format!(
                        "Set by Steam itself (every game gets these): `{}`",
                        steam.join(" ")
                    ));
                }
            }
            if let Some(k) = &l.kernel {
                software.push(format!("Kernel in that start: {k}"));
            }
        }
    }
    if !software.is_empty() {
        detail.push_str("\n## What the game ran on\n\n");
        for l in &software {
            detail.push_str(&format!("- {l}\n"));
        }
    }
    if let Some(n) =
        note.filter(|n| !n.summary.trim().is_empty() || !n.description.trim().is_empty())
    {
        top.push_str("\n## In your words\n\n");
        if !n.summary.trim().is_empty() {
            top.push_str(&format!("**{}**\n\n", n.summary.trim()));
        }
        if !n.description.trim().is_empty() {
            top.push_str(&format!("{}\n", n.description.trim()));
        }
    }
    let s = match s.split_once('\n') {
        Some((title, rest)) if title.starts_with("# ") => {
            format!("{title}\n\n{top}\n{}", rest.trim_start_matches('\n'))
        }
        _ => format!("{top}\n{s}"),
    };
    // The driver's own messages around this game's crashes (all crashes for a general report).
    let crash_times: Vec<crate::clock::DateTime> = events
        .iter()
        .filter(|e| game.is_none_or(|g| e.app_id.as_deref() == Some(g.app_id.as_str())))
        .map(|e| e.at)
        .take(6)
        .collect();
    let log_texts: Vec<&str> = [journal_prev.as_deref(), journal_now.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let mut window = details::crash_window(&log_texts, &crash_times);
    // Crashes from older boots aren't in those two logs: ask the journal for the minute around
    // each one, whatever boot it was in (only when reading the real journal).
    if std::env::var_os("CACHYPLAY_KERNEL_LOG_FILE").is_none() {
        let mut extra: Vec<String> = Vec::new();
        for c in &crash_times {
            if !details::crash_window(&log_texts, std::slice::from_ref(c)).is_empty() {
                continue;
            }
            let fmt = |t: crate::clock::DateTime| t.strftime("%Y-%m-%d %H:%M:%S").to_string();
            let (from, to) = (
                fmt(*c - crate::clock::secs(30)),
                fmt(*c + crate::clock::secs(30)),
            );
            if let Some(t) = capture(
                "journalctl",
                &[
                    "-k",
                    "--since",
                    &from,
                    "--until",
                    &to,
                    "-o",
                    "short-iso",
                    "--no-pager",
                ],
                TOOL_TIMEOUT,
            ) {
                extra.push(crate::evidence::drop_noise(&t));
            }
        }
        let extra_refs: Vec<&str> = extra.iter().map(String::as_str).collect();
        for l in details::crash_window(&extra_refs, &crash_times) {
            if !window.contains(&l) {
                window.push(l);
            }
        }
        window.sort_by_key(|l| l.split_whitespace().next().unwrap_or_default().to_string());
    }
    let s = format!("{s}{detail}{}", details::crash_window_section(&window));
    files.push(("00-summary.md".into(), crate::possessives(&s)));
    // A short section for each place the report may go.
    {
        let xid: Vec<String> = window
            .iter()
            .filter(|l| l.contains("Xid") || l.contains("GSP") || l.contains("amdgpu"))
            .cloned()
            .collect();
        let symptom = if xid.iter().any(|l| l.contains("109")) {
            "GPU hang (NVIDIA Xid 109, CTX SWITCH TIMEOUT)".to_string()
        } else if !crash_times.is_empty() {
            "graphics driver crash".to_string()
        } else if !choices.summary.trim().is_empty() {
            choices.summary.trim().to_string()
        } else {
            "problem report".to_string()
        };
        let header_map: std::collections::BTreeMap<&str, String> =
            header(paths).into_iter().collect();
        let tried: Vec<String> = game
            .map(|g| crate::tries::load(paths, &g.app_id))
            .map(|t| {
                t.all_ruled_out()
                    .iter()
                    .map(|x| format!("{}: {}", x.label, x.ruled_out.clone().unwrap_or_default()))
                    .collect()
            })
            .unwrap_or_default();
        let facts = details::Facts {
            game: game.map(|g| g.name.as_str()),
            app_id: game.map(|g| g.app_id.as_str()),
            build: game.map(|g| g.build_id.clone()).filter(|b| !b.is_empty()),
            card: card.as_ref(),
            driver: details::nvidia_driver(&src),
            kernel: header_map.get("Kernel").cloned().unwrap_or_default(),
            distro: header_map.get("Distro").cloned().unwrap_or_default(),
            desktop: ["Desktop", "Session"]
                .iter()
                .filter_map(|k| header_map.get(k).cloned())
                .filter(|v| !v.is_empty() && v != "unknown")
                .collect::<Vec<_>>()
                .join(" "),
            proton: proton_used.clone(),
            layers: layers.clone(),
            symptom,
            xid_lines: xid,
            screens: screens
                .iter()
                .map(|x| format!("{} {}", x.name, x.mode))
                .collect(),
            tried,
            packages: vec![],
        };
        for (file, text) in details::destinations(&facts) {
            files.push((file.to_string(), text));
        }
    }

    files.push((
        "01-system.json".into(),
        serde_json::to_string_pretty(&system_info())?,
    ));

    if let (Some(g), Some(ctx)) = (game, ctx) {
        let status = ctx.status(g).ok();
        files.push((
            "02-game.json".into(),
            serde_json::to_string_pretty(&json!({
                "app_id": g.app_id,
                "name": g.name,
                "picked_automatically": auto_game.is_some(),
                "build_id": g.build_id,
                "last_updated": g.last_updated.and_then(crate::clock::from_unix).map(|t| crate::clock::rfc3339(&t)),
                "compat_tool": ctx.steam.compat_tool(&g.app_id),
                "has_proton_prefix": ctx.steam.compatdata(g).is_some(),
                "install_dir": g.install_dir,
                "filesystem": mount_info(&g.install_dir),
                "launch_options": status.as_ref().map(|s| &s.launch_options),
                "cachyplay_applied": status.as_ref().map(|s| s.applied),
                "edited_outside_cachyplay": status.as_ref().map(|s| s.edited_since),
                "steam_install": format!("{:?}", ctx.steam.kind),
                "recent_launches": launches,
            }))?,
        ));
        files.push((
            "03-changes.json".into(),
            serde_json::to_string_pretty(&json!({
                "snapshot": ctx.snapshot(&g.app_id),
                "change_log": ctx.change_log(&g.app_id),
            }))?,
        ));
        files.push((
            "04-user-tweaks.json".into(),
            serde_json::to_string_pretty(&json!({
                "user_launch_options": status.as_ref().map(|s| &s.user_options),
                "file_tweaks": status.as_ref().map(|s| &s.tweaks),
            }))?,
        ));
    }
    if let Some(l) = proton_log.filter(|_| choices.proton_log) {
        files.push((
            format!(
                "logs/proton-steam-{}.log",
                game.map(|g| g.app_id.as_str()).unwrap_or("game")
            ),
            l,
        ));
    }
    for (name, text) in unity_logs {
        files.push((format!("logs/unity-{name}"), text));
    }
    if let Some(j) = journal_now {
        files.push(("logs/kernel-warnings.log".into(), tail_lines(&j, 1500)));
    }
    if let Some(j) =
        journal_prev.filter(|j| !j.trim().is_empty() && !j.contains("-- No entries --"))
    {
        files.push((
            "logs/kernel-warnings-previous-boot.log".into(),
            tail_lines(&j, 800),
        ));
    }
    if let Some(c) = ctx {
        // Only Steam's game start/stop lines: enough to see what ran when, nothing else.
        let console = c.steam.game_log_lines();
        let lines: Vec<&str> = console.lines().collect();
        if !lines.is_empty() {
            files.push((
                "logs/steam-game-sessions.log".into(),
                tail_lines(&lines.join("\n"), 300),
            ));
        }
    }
    if let Some(l) = read_capped(&paths.log_file(), HEAD, TAIL) {
        files.push(("logs/cachyplay.log".into(), l));
    }
    // This session's lines from memory (kept even if the log file was just rotated).
    let session = crate::logging::recent();
    if !session.is_empty() {
        files.push(("logs/this-session.txt".into(), session.join("\n") + "\n"));
    }
    // The newest crash trace of the desktop app, if any.
    if let Some(trace) = std::fs::read_dir(crate::crash::crash_dir(paths))
        .ok()
        .and_then(|rd| rd.flatten().map(|e| e.path()).max())
        .and_then(|p| read_capped(&p, HEAD, TAIL))
    {
        files.push(("logs/last-crash.txt".into(), trace));
    }

    // Write to a temp file next to the destination, then rename: no half-written reports.
    fs::create_dir_all(&dir)?;
    let tmp = dir.join(format!(".{name}.part"));
    let folder = name.trim_end_matches(".zip");
    {
        let f = fs::File::create(&tmp).with_context(|| format!("creating {}", tmp.display()))?;
        let mut zip = zip::ZipWriter::new(f);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (path, body) in &files {
            zip.start_file(format!("{folder}/{path}"), opts)?;
            zip.write_all(redact.apply(body).as_bytes())?;
        }
        zip.finish()?.sync_all()?;
    }
    let dest = dir.join(&name);
    fs::rename(&tmp, &dest)?;
    let text = files
        .iter()
        .find(|(p, _)| p == "00-summary.md")
        .map(|(_, body)| redact.apply(body))
        .unwrap_or_default();
    let destinations = files
        .iter()
        .filter(|(p, _)| p.starts_with("0") && p.contains("-for-"))
        .map(|(p, body)| (p.clone(), redact.apply(body)))
        .collect();
    Ok(Report {
        path: dest,
        files: files.into_iter().map(|(p, _)| p).collect(),
        text,
        destinations,
    })
}

/// "a", "a and b", "a, b and c".
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
