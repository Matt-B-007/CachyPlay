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
mod sections;
use sections::*;
mod pc;
mod redact;
mod system;
#[cfg(test)]
mod tests;
mod tried;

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

    let i = Inputs {
        paths,
        ctx,
        game,
        auto_game: auto_game.as_ref(),
        general,
        clicked: &clicked,
        logs: &logs,
        events: &events,
        display_errors: &display_errors,
        journal_now: &journal_now,
        journal_prev: &journal_prev,
        launches: &launches,
        sessions_all: &sessions_all,
        last_start,
        proton_log: &proton_log,
        proton_note: &proton_note,
        findings: &findings,
        choices: &choices,
        game_name: &game_name,
    };

    // ---------- 00-summary.md ----------
    let mut s = String::new();
    s.push_str("# CachyPlay bug report\n\n");
    game_overview(&mut s, &i);
    crashes_section(&mut s, &i);
    gpu_during_start(&mut s, &mut files, &i);
    let any_suggestions = fixes_section(&mut s, &i);
    performance_recording(&mut s, &mut files, &i);
    notes_and_patterns(&mut s, &i, any_suggestions);
    // The standard header, and what the person wrote, go first.
    let top = top_section(paths, ctx, &clicked, note);
    let d = details_sections(&i);
    let s = match s.split_once('\n') {
        Some((title, rest)) if title.starts_with("# ") => {
            format!("{title}\n\n{top}\n{}", rest.trim_start_matches('\n'))
        }
        _ => format!("{top}\n{s}"),
    };
    // The driver's own messages around this game's crashes (all crashes for a general report).
    let (window, crash_times) = crash_window_for(&i);
    // How this game did on each Proton, what other players found, and the gaps in this report.
    let ev = match (game, ctx) {
        (Some(g), Some(c)) => Some(crate::advice::gather(c, g, &logs)),
        _ => None,
    };
    let mut s = s;
    if let (Some(ev), Some(c)) = (&ev, ctx) {
        s.push_str(&tried::protons_section(c, ev));
        s.push_str(&tried::players_section(ev));
    }
    s.push_str(&tried::unchecked_section(&i, ev.as_ref()));
    let s = format!("{s}{}{}", d.detail, details::crash_window_section(&window));
    files.push(("00-summary.md".into(), crate::possessives(&s)));
    // A short section for each place the report may go.
    files.extend(destination_files(&i, &window, &crash_times, &d));
    files.extend(attachment_files(&i, &unity_logs)?);
    write_zip(&dir, &name, files, &redact)
}

/// "a", "a and b", "a, b and c".
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
