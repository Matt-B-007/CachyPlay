// SPDX-License-Identifier: GPL-3.0-or-later
//! What the commands need from the window around them: telling it about events (`emit`), and
//! closing or restarting the app. The bridge plugs itself in once the window exists.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

type Sink = Box<dyn Fn(&str, String) + Send + Sync>;
static SINK: OnceLock<Sink> = OnceLock::new();

/// Set when "Restart" was asked: main starts CachyPlay again after this copy has closed.
pub static RESTART: AtomicBool = AtomicBool::new(false);

pub fn set_sink(sink: Sink) {
    let _ = SINK.set(sink);
}

/// Tell the window something happened ("live", "show", "show-game", "how-ended",
/// "how-ended-close", "quit", "pad"). Dropped before the window
/// exists: it reads everything fresh when it opens.
pub fn emit(name: &str, data: impl serde::Serialize) {
    if let Some(sink) = SINK.get() {
        sink(
            name,
            serde_json::to_string(&data).unwrap_or_else(|_| "null".into()),
        );
    }
}

/// Bring the window to the front (the tray, or a second launch). On Wayland, KWin only lets a
/// window come forward with the activation token from the click that asked for it.
pub fn show_window_with(token: Option<String>) {
    emit("show", token.unwrap_or_default());
}

/// Close CachyPlay normally (the window closes, then main cleans up).
pub fn quit() {
    emit("quit", ());
}

pub fn restart() {
    RESTART.store(true, Ordering::Relaxed);
    quit();
}

pub fn log(message: &str) {
    if let Ok(p) = cachyplay_core::paths::Paths::from_env() {
        cachyplay_core::logging::write(&p, message);
    }
}
