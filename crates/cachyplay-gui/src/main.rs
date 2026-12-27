// SPDX-License-Identifier: GPL-3.0-or-later
//! CachyPlay desktop app. A Qt/Kirigami window over a thin Rust layer: every command calls into
//! `cachyplay-core`, through `bridge` (the one object QML talks to) and `dispatch`.

use cachyplay_core::library::{self, GameDetail, Overview};
use cachyplay_core::manage::{touched_accounts, Ctx, Outcome};
use cachyplay_core::paths::Paths;
use cachyplay_core::recipes::Facts;
use cachyplay_core::{install, report, update};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

mod bridge;
mod dispatch;
mod pad;
mod qtapp;
mod restart;
mod shell;
mod single;
mod tray;

mod app;
mod cover;
mod fixes;
mod friends;
mod game;
mod reports;
mod settings;
#[cfg(test)]
mod tests;
mod updates;
mod watch;

use app::*;
use cover::*;
use fixes::*;
use friends::*;
use game::*;
use reports::*;
use settings::*;
use updates::*;
use watch::*;

type CmdResult<T> = Result<T, String>;

fn paths() -> CmdResult<Paths> {
    Paths::from_env().map_err(|e| format!("{e:#}"))
}

fn ctx(paths: &Paths) -> CmdResult<Ctx> {
    let mut c = Ctx::new(paths.clone()).map_err(|e| format!("{e:#}"))?;
    if let Some(p) = std::env::var_os("CACHYPLAY_PROC_ROOT") {
        c.proc_root = PathBuf::from(p); // tests only
    }
    Ok(c)
}

fn facts() -> &'static Facts {
    static FACTS: OnceLock<Facts> = OnceLock::new();
    FACTS.get_or_init(Facts::detect)
}

/* ---------- "closed unexpectedly" ---------- */

static LAST_CRASH: Mutex<Option<cachyplay_core::crash::LastCrash>> = Mutex::new(None);

fn last_crash() -> Option<cachyplay_core::crash::LastCrash> {
    LAST_CRASH.lock().ok().and_then(|c| c.clone())
}

fn dismiss_crash() {
    if let Ok(mut c) = LAST_CRASH.lock() {
        *c = None;
    }
}

/// Errors in the window itself (window.onerror) go into CachyPlay's log.
fn log_ui_error(message: String) {
    if let Ok(p) = paths() {
        let msg: String = message.chars().take(2000).collect();
        cachyplay_core::logging::write(&p, &format!("window error: {msg}"));
    }
}

/// The window's QML files, all built into the program (checked by `--self-test --quick`).
const WINDOW_FILES: &[&str] = include!(concat!(env!("OUT_DIR"), "/window_files.rs"));

/// `cachyplay-gui --version`, `--self-test [--quick]`: answered without opening a window.
fn answer_flags() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version") {
        println!("cachyplay-gui {}", cachyplay_core::VERSION);
        return Some(0);
    }
    if !args.iter().any(|a| a == "--self-test") {
        return None;
    }
    let p = match Paths::from_env() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("[FAIL] {e:#}");
            return Some(1);
        }
    };
    let mut lines = match cachyplay_core::selftest::quick(&p) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[FAIL] {e:#}");
            return Some(1);
        }
    };
    if let Some(f) = qtapp::missing_window_files().first() {
        eprintln!("[FAIL] the window's {f} is missing from this build");
        return Some(1);
    }
    lines.push("Window files built in".into());
    for l in lines {
        println!("[ok  ] {l}");
    }
    if !args.iter().any(|a| a == "--quick") {
        for c in cachyplay_core::pccheck::self_test(&p) {
            println!("[{:?}] {}: {}", c.level, c.title, c.detail);
        }
    }
    println!("Self-test passed.");
    Some(0)
}

/// Logging out, shutting down or `kill` send SIGTERM/SIGHUP/SIGINT: close normally (removing the
/// running marker) instead of being cut off, so the next start doesn't say it closed unexpectedly.
fn close_on_signals() {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let Ok(mut signals) = signal_hook::iterator::Signals::new([SIGTERM, SIGHUP, SIGINT]) else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            if signals.forever().next().is_some() {
                if let Ok(p) = paths() {
                    cachyplay_core::crash::clean_exit(&p);
                }
                single::release();
                shell::quit();
                // The window normally closes at once; don't hang on if it can't.
                std::thread::sleep(Duration::from_secs(3));
                std::process::exit(0);
            }
        });
}

/// `--check-window`: open the window, go through every page once, and close (scripts/check.sh
/// runs it with the demo games and fails on any QML error it prints).
static WINDOW_CHECK: AtomicBool = AtomicBool::new(false);
/// This system, from /etc/os-release: CachyPlay runs only on CachyOS.
static SYSTEM: std::sync::LazyLock<cachyplay_core::os::System> =
    std::sync::LazyLock::new(cachyplay_core::os::system);

fn main() {
    if let Some(code) = answer_flags() {
        std::process::exit(code);
    }
    let checking = std::env::args().any(|a| a == "--check-window");
    WINDOW_CHECK.store(checking, Ordering::Relaxed);
    // Not CachyOS: one screen saying so, and nothing else runs (no Steam, settings, tray or updates).
    if !SYSTEM.cachyos {
        std::env::set_var("CACHYPLAY_WINDOW", "NotCachyOS.qml");
        std::process::exit(qtapp::ffi::run_window());
    }
    if let Some(id) = game_argument(&std::env::args().collect::<Vec<_>>()) {
        let _ = OPEN_GAME.set(id);
    }
    // A second start brings the open window to the front instead.
    if !checking && single::hand_over() {
        return;
    }
    if let Ok(p) = Paths::from_env() {
        // Before anything writes to the settings folder: a new install has none yet.
        let new = !p.config.join("settings.json").exists() && !p.config.join("version").exists();
        NEW_INSTALL.store(new, Ordering::Relaxed);
        let before = std::fs::read_to_string(p.config.join("version")).unwrap_or_default();
        let before = before.trim();
        let _ = UPDATED_FROM.set(
            (!before.is_empty() && before != cachyplay_core::VERSION).then(|| before.to_string()),
        );
        cachyplay_core::crash::install_panic_hook(&p, "cachyplay-gui");
        let previous = cachyplay_core::crash::check(&p, std::path::Path::new("/proc"));
        if let Ok(mut c) = LAST_CRASH.lock() {
            *c = previous;
        }
        cachyplay_core::housekeeping::protect_settings(&p);
        cachyplay_core::install::refresh_menu_entries(&p);
        cachyplay_core::crash::claim(&p, std::path::Path::new("/proc"));
        let settings = update::Settings::load_read_only(&p);
        // Big-screen mode: everything one and a half times the size (read when Qt starts).
        if settings.big_screen && std::env::var_os("QT_SCALE_FACTOR").is_none() {
            std::env::set_var("QT_SCALE_FACTOR", "1.5");
        }
        if settings.tray && !checking {
            if let Err(e) = tray::apply(true) {
                cachyplay_core::logging::write(&p, &format!("tray: {e}"));
            }
        }
    }
    if !checking {
        single::listen();
    }
    close_on_signals();
    let _ = std::thread::Builder::new()
        .name("watcher".into())
        .spawn(watch);
    pad::start();
    let code = qtapp::ffi::run_window();
    if let Ok(p) = Paths::from_env() {
        cachyplay_core::crash::clean_exit(&p);
        if code == 3 {
            cachyplay_core::logging::write(
                &p,
                "the window couldn't be loaded (is Kirigami installed?)",
            );
        }
    }
    if !checking {
        single::release();
    }
    if shell::RESTART.load(Ordering::Relaxed) {
        restart::start_again();
    }
    std::process::exit(code);
}
