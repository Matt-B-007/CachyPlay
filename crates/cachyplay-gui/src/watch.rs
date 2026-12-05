// SPDX-License-Identifier: GPL-3.0-or-later
//! Watching for changes so the window doesn't have to keep asking.

use super::*;

/* ---------- watching for changes (instead of the window asking every few seconds) ---------- */

/// Whether the window can be seen and has focus. Hidden: nothing is refreshed; unfocused: slower.
pub(super) static VISIBLE: AtomicBool = AtomicBool::new(true);
pub(super) static FOCUSED: AtomicBool = AtomicBool::new(true);
/// Set when the window comes back, so the watcher looks at once instead of waiting.
pub(super) static CHECK_NOW: AtomicBool = AtomicBool::new(true);
/// "Apply now" asked Steam to close at this moment: open it again once it has closed and the
/// waiting changes have run. Forgotten after a few minutes, so a later close the player makes
/// themselves never reopens Steam.
static REOPEN_ASKED: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
const REOPEN_WITHIN: Duration = Duration::from_secs(180);

pub(super) fn reopen_steam_after_close() {
    if let Ok(mut r) = REOPEN_ASKED.lock() {
        *r = Some(Instant::now());
    }
    CHECK_NOW.store(true, Ordering::Relaxed);
}

pub(super) fn cancel_reopen() {
    if let Ok(mut r) = REOPEN_ASKED.lock() {
        *r = None;
    }
}

/// True once per "Apply now", if Steam closed soon enough after it.
fn take_reopen() -> bool {
    REOPEN_ASKED
        .lock()
        .ok()
        .and_then(|mut r| r.take())
        .is_some_and(|at| at.elapsed() < REOPEN_WITHIN)
}

/// How long the watcher waits between looks.
pub(super) fn watch_interval(visible: bool, focused: bool, waiting: bool) -> Duration {
    match (visible, focused) {
        (true, true) => Duration::from_secs(3),
        (true, false) => Duration::from_secs(10),
        // Hidden: the window isn't redrawn at all; a light look keeps the tray or notifications
        // current and runs changes waiting for Steam to close.
        (false, _) if waiting => Duration::from_secs(5),
        (false, _) => Duration::from_secs(10),
    }
}

/// The window tells the watcher when it's hidden (minimized, another workspace) or shown again.
#[tauri::command]
pub(super) fn set_visible(visible: bool) {
    VISIBLE.store(visible, Ordering::Relaxed);
    if visible {
        CHECK_NOW.store(true, Ordering::Relaxed);
    }
}

/// A background thread that looks at Steam and CachyPlay's data, and tells the window (event
/// "live") only when something changed: Steam opened or closed, a game started, ended or crashed,
/// or a change waiting for Steam ran. Linux has no simple signal for "a game started", so this is
/// a cheap look every few seconds on this thread, never on the window's thread.
pub(super) fn watch(app: tauri::AppHandle) {
    use cachyplay_core::live::{self, SteamState};
    let mut last_sent: Option<Live> = None;
    let mut last_steam: Option<SteamState> = None;
    let mut last_look = Instant::now() - Duration::from_secs(60);
    let mut pending_ran: Vec<String> = Vec::new();
    // The tray/notification status, worked out again only when something changed.
    let mut status_key: Option<(String, SteamState, bool, bool)> = None;
    let mut last_status: Option<tray::Status> = None;
    // Finding Steam and the logged-in account, kept for a minute (sooner if it failed).
    let mut kept_ctx: Option<(Instant, CmdResult<Ctx>)> = None;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let Ok(p) = paths() else { continue };
        let visible = VISIBLE.load(Ordering::Relaxed);
        let waiting_now = !live::queue(&p).is_empty();
        let every = watch_interval(visible, FOCUSED.load(Ordering::Relaxed), waiting_now);
        let due = last_look.elapsed() >= every;
        if !(due || (visible && CHECK_NOW.swap(false, Ordering::Relaxed))) {
            continue;
        }
        last_look = Instant::now();
        let stale = kept_ctx
            .as_ref()
            .is_none_or(|(at, c)| c.is_err() || at.elapsed() >= Duration::from_secs(60));
        if stale {
            kept_ctx = Some((Instant::now(), ctx(&p)));
        }
        let Some((_, c)) = kept_ctx.as_ref() else {
            continue;
        };
        let c = c.as_ref().map_err(Clone::clone);
        let steam = c
            .as_ref()
            .map(|c| live::steam_state(&c.proc_root))
            .unwrap_or(SteamState::Closed);
        if let Ok(c) = &c {
            if last_steam.is_some_and(|s| s != SteamState::Closed)
                && steam == SteamState::Closed
                && waiting_now
            {
                let bin = library::installed_cli(&p);
                match live::run_queue(c, bin.as_deref()) {
                    Ok(lines) => pending_ran.extend(lines),
                    Err(e) => pending_ran.push(format!("{e:#}")),
                }
            }
            if last_steam.is_some_and(|s| s != SteamState::Closed)
                && steam == SteamState::Closed
                && take_reopen()
            {
                if let Err(e) = super::game::open_steam() {
                    pending_ran.push(e);
                }
            }
        }
        last_steam = Some(steam);
        let token = c.as_ref().map(|c| live::token(c)).unwrap_or_default();

        // Tray icon, or a desktop notification when the tray is off.
        let tray_on = update::Settings::load_read_only(&p).tray;
        // The tray library installed while CachyPlay runs: show the icon without a restart.
        if tray_on && app.tray_by_id("main").is_none() && tray::supported() {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = tray::apply(&handle, true);
            });
            status_key = None;
        }
        let key = (
            token.clone(),
            steam,
            tray::UPDATE_READY.load(Ordering::Relaxed),
            c.is_ok(),
        );
        if status_key.as_ref() != Some(&key) {
            status_key = Some(key);
            let status = tray::compute(&p, c.clone());
            let became_problem = status.state == tray::State::Problem
                && last_status
                    .as_ref()
                    .is_some_and(|s| s.state != tray::State::Problem);
            if tray_on {
                tray::update(&app, &status);
            } else if became_problem && !(visible && FOCUSED.load(Ordering::Relaxed)) {
                tray::notify(
                    "A game crashed",
                    &format!(
                        "{}. Open CachyPlay to see why and what to try.",
                        status.tooltip.trim_start_matches("CachyPlay: ")
                    ),
                );
            }
            last_status = Some(status);
        }

        if !visible {
            continue; // nothing is redrawn while hidden; the window catches up when shown
        }
        let Ok(_) = &c else { continue };
        let now = Live {
            steam,
            token,
            waiting: live::queue(&p),
            ran: std::mem::take(&mut pending_ran),
        };
        let changed = last_sent.as_ref().is_none_or(|l| {
            l.steam != now.steam || l.token != now.token || l.waiting != now.waiting
        });
        if changed || !now.ran.is_empty() {
            let _ = app.emit("live", &now);
            last_sent = Some(Live { ran: vec![], ..now });
        }
    }
}
