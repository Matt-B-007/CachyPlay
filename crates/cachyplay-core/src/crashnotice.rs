// SPDX-License-Identifier: GPL-3.0-or-later
//! The notice when a game crashes: its words, and sending it when CachyPlay's window isn't open.
//!
//! With the window open (or in the tray), its watcher sends the notice. Without it, the background
//! step after a start through CachyPlay does ([`after_start`]), so a crash doesn't go unnoticed.

use crate::advice::Summary;
use std::time::Duration;

/// How long the background step waits for a click on the notice before it ends.
const WAIT_FOR_CLICK: Duration = Duration::from_secs(600);

/// The game's name, what happened and the next step, in the game page's own words.
pub fn text(name: &str, summary: &Summary) -> (String, String) {
    let next = match summary.todo.as_deref() {
        // "Fix it" is a button on the game's page, which the notice opens.
        Some(t) if t.starts_with("Press Fix it") => {
            format!(
                "Open the game and press Fix it{}",
                &t["Press Fix it".len()..]
            )
        }
        Some(t) => t.to_string(),
        None => "Open the game to see why and what to try.".into(),
    };
    let what = summary.what.trim();
    let body = if what.is_empty() {
        next
    } else {
        format!("{what} {next}")
    };
    (format!("{name} stopped unexpectedly"), body)
}

/// Whether the background step after a start should send the notice: the graphics driver crashed
/// during the game's newest start, CachyPlay's window isn't there to say so, and the launch helper
/// didn't already (it does when the game exits with an error or closes at once).
pub fn wanted(driver_crashed: bool, window_open: bool, launch_failed: bool) -> bool {
    driver_crashed && !window_open && !launch_failed
}

/// After a start through CachyPlay: send the notice if it's [`wanted`], and open the game's page
/// if it's clicked.
pub fn after_start(ctx: &crate::manage::Ctx, game: &crate::steam::Game) {
    if std::env::var_os("CACHYPLAY_NO_NOTIFY").is_some() {
        return;
    }
    let logs = crate::evidence::kernel_logs();
    let now = crate::crashmatch::now_local();
    let events = crate::evidence::crash_events(&ctx.paths, Some(ctx), &logs, now);
    let crashed = crate::history::last_start_crashed(&ctx.sessions(), &game.app_id, &events);
    let launch_failed = crate::wrapper::recent_launches(&ctx.paths, &game.app_id, 1)
        .first()
        .is_some_and(|l| l.failed);
    let window_open = crate::crash::window_running(&ctx.paths, std::path::Path::new("/proc"));
    if !wanted(crashed, window_open, launch_failed) {
        return;
    }
    let (title, body) = text(&game.name, &crate::advice::insights(ctx, game).summary);
    if send(&title, &body) {
        open_window(&game.app_id);
    }
}

/// Send the notice with an "Open the game" button. True when it was clicked.
fn send(title: &str, body: &str) -> bool {
    let plain = ["--app-name=CachyPlay", "--icon=cachyplay", title, body];
    let with_button = [
        "--app-name=CachyPlay",
        "--icon=cachyplay",
        "--wait",
        "--action=default=Open the game",
        "--action=open=Open the game",
        title,
        body,
    ];
    match crate::sys::run("notify-send", &with_button, WAIT_FOR_CLICK) {
        Some((true, out, _)) => matches!(out.trim(), "open" | "default"),
        // An older notify-send without buttons: the plain notice.
        Some((false, _, _)) => {
            let _ = crate::sys::run("notify-send", &plain, Duration::from_secs(10));
            false
        }
        None => false,
    }
}

/// Open CachyPlay's window on a game's page.
fn open_window(app_id: &str) {
    let gui = std::env::current_exe()
        .ok()
        .and_then(|e| e.canonicalize().ok())
        .map(|e| e.with_file_name("cachyplay-gui"))
        .filter(|g| g.is_file())
        .unwrap_or_else(|| "cachyplay-gui".into());
    let _ = std::process::Command::new(gui)
        .arg("--game")
        .arg(app_id)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_notice_per_crash() {
        assert!(
            wanted(true, false, false),
            "window closed: the background step says it"
        );
        assert!(
            !wanted(true, true, false),
            "window open: its watcher says it"
        );
        assert!(
            !wanted(true, false, true),
            "the launch helper already said it"
        );
        assert!(!wanted(false, false, false), "no driver crash");
    }
}
