// SPDX-License-Identifier: GPL-3.0-or-later
//! CachyPlay desktop app. A thin Tauri shell: every command calls into `cachyplay-core`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
use tauri::Emitter;

mod tray;

mod app;
mod cover;
mod fixes;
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

#[tauri::command]
fn last_crash() -> Option<cachyplay_core::crash::LastCrash> {
    LAST_CRASH.lock().ok().and_then(|c| c.clone())
}

#[tauri::command]
fn dismiss_crash() {
    if let Ok(mut c) = LAST_CRASH.lock() {
        *c = None;
    }
}

/// Errors in the window itself (window.onerror) go into CachyPlay's log.
#[tauri::command(async)]
fn log_ui_error(message: String) {
    if let Ok(p) = paths() {
        let msg: String = message.chars().take(2000).collect();
        cachyplay_core::logging::write(&p, &format!("window error: {msg}"));
    }
}

/// The window's files, all built into the program (checked by `--self-test --quick`).
const WINDOW_FILES: [&str; 17] = [
    "index.html",
    "tokens.css",
    "style.css",
    "js/core.js",
    "js/rail.js",
    "js/game.js",
    "js/overview.js",
    "js/perf.js",
    "js/home.js",
    "js/fixes.js",
    "js/actions.js",
    "js/live.js",
    "js/report.js",
    "js/updates.js",
    "js/settings.js",
    "js/menus.js",
    "js/main.js",
];

/// The window's scripts (ui/js), in the order index.html loads them, for the tests.
#[cfg(test)]
const SCRIPTS: [(&str, &str); 14] = [
    ("js/core.js", include_str!("../ui/js/core.js")),
    ("js/rail.js", include_str!("../ui/js/rail.js")),
    ("js/game.js", include_str!("../ui/js/game.js")),
    ("js/overview.js", include_str!("../ui/js/overview.js")),
    ("js/perf.js", include_str!("../ui/js/perf.js")),
    ("js/home.js", include_str!("../ui/js/home.js")),
    ("js/fixes.js", include_str!("../ui/js/fixes.js")),
    ("js/actions.js", include_str!("../ui/js/actions.js")),
    ("js/live.js", include_str!("../ui/js/live.js")),
    ("js/report.js", include_str!("../ui/js/report.js")),
    ("js/updates.js", include_str!("../ui/js/updates.js")),
    ("js/settings.js", include_str!("../ui/js/settings.js")),
    ("js/menus.js", include_str!("../ui/js/menus.js")),
    ("js/main.js", include_str!("../ui/js/main.js")),
];

/// `cachyplay-gui --version`, `--self-test [--quick]`: answered without opening a window.
fn answer_flags(context: &tauri::Context) -> Option<i32> {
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
    for page in WINDOW_FILES {
        if context
            .assets()
            .get(&tauri::utils::assets::AssetKey::from(page))
            .is_none()
        {
            eprintln!("[FAIL] the window's {page} is missing from this build");
            return Some(1);
        }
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
fn close_on_signals(app: tauri::AppHandle) {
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
                app.exit(0);
            }
        });
}

fn main() {
    let context = tauri::generate_context!();
    if let Some(code) = answer_flags(&context) {
        std::process::exit(code);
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
    }
    let app = tauri::Builder::default()
        // Must be first: a second launch hands over to this window and exits.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            tray::show_window(app);
        }))
        .register_asynchronous_uri_scheme_protocol("cover", |_ctx, request, responder| {
            let path = request.uri().path().to_string();
            std::thread::spawn(move || responder.respond(cover_response(&path)));
        })
        .setup(|app| {
            // By now a second launch has handed over and exited, so this is the copy that stays.
            if let Ok(p) = paths() {
                cachyplay_core::crash::claim(&p, std::path::Path::new("/proc"));
            }
            close_on_signals(app.handle().clone());
            if let Ok(p) = paths() {
                if update::Settings::load_read_only(&p).tray {
                    if let Err(e) = tray::apply(app.handle(), true) {
                        cachyplay_core::logging::write(&p, &format!("tray: {e}"));
                    }
                }
            }
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("watcher".into())
                .spawn(move || watch(handle))?;
            Ok(())
        })
        .on_window_event(|_w, event| {
            if let tauri::WindowEvent::Focused(f) = event {
                FOCUSED.store(*f, Ordering::Relaxed);
                if *f {
                    CHECK_NOW.store(true, Ordering::Relaxed);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            report_header,
            report_folders,
            whats_new,
            app_info,
            skip_version,
            quit_app,
            set_visible,
            last_crash,
            dismiss_crash,
            log_ui_error,
            overview,
            game_detail,
            set_enabled,
            set_prefer_card,
            live_status,
            queue_action,
            keep_in_steam,
            undo_keep_in_steam,
            auto_enable_new,
            desktop_notice,
            cancel_waiting,
            close_steam,
            steam_busy,
            apply_now,
            open_steam,
            set_your_settings,
            reset_shader_cache,
            undo_change,
            try_again,
            undo_shader_cache,
            set_run_note,
            set_online_only,
            set_recording,
            switch_compat_tool,
            undo_compat_tool,
            set_obs_capture,
            set_obs_all,
            obs_settings,
            create_report,
            open_folder,
            restore_all,
            uninstall,
            install_self,
            update_status,
            set_channel,
            dismiss_notice,
            show_dismissed_notices,
            compat_tool_state,
            set_compat_tool,
            install_update,
            roll_back,
            restart_app,
            saved_reports,
            game_insights,
            fix_it,
            set_verdict,
            pc_check,
            delete_proton_logs,
            self_test,
            reset_prefix,
            undo_prefix_reset,
            delete_kept_prefixes,
            protondb_rating,
            app_settings,
            set_app_setting,
            desktop_theme,
            tray_library,
            open_url,
            apply_fix,
            game_settings_all,
            export_settings
        ])
        .build(context)
        .expect("error while starting CachyPlay");
    app.run(|_app, event| {
        if let tauri::RunEvent::Exit = event {
            if let Ok(p) = Paths::from_env() {
                cachyplay_core::crash::clean_exit(&p);
            }
        }
    });
}
