// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for CachyPlay's settings.

use super::*;

#[tauri::command(async)]
pub(super) fn app_settings() -> CmdResult<update::Settings> {
    Ok(update::Settings::load(&paths()?))
}

/// Change one setting: "protondb", "big_screen", "daily_check", "tour_seen", "tray" (true/false)
/// or "theme".
#[tauri::command(async)]
pub(super) fn set_app_setting(
    app: tauri::AppHandle,
    key: String,
    value: serde_json::Value,
) -> CmdResult<()> {
    let p = paths()?;
    let mut s = update::Settings::load(&p);
    match key.as_str() {
        "protondb" => s.protondb = value.as_bool().unwrap_or(false),
        "big_screen" => s.big_screen = value.as_bool().unwrap_or(false),
        "daily_check" => s.daily_check = value.as_bool().unwrap_or(true),
        "tour_seen" => s.tour_seen = value.as_bool().unwrap_or(true),
        "tray" => s.tray = value.as_bool().unwrap_or(false),
        "auto_on_new" => s.auto_on_new = value.as_bool().unwrap_or(false),
        "theme" => {
            s.theme = value
                .as_str()
                .filter(|t| ["system", "dark", "light"].contains(t))
                .map(str::to_string)
        }
        _ => return Err(format!("unknown setting {key}")),
    }
    s.save(&p).map_err(|e| format!("{e:#}"))?;
    if key == "tray" {
        let on = s.tray;
        let (tx, rx) = std::sync::mpsc::channel();
        let handle = app.clone();
        app.run_on_main_thread(move || {
            let _ = tx.send(tray::apply(&handle, on));
        })
        .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())??;
        CHECK_NOW.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// "dark" or "light" from the desktop's own settings, or None if it doesn't say.
#[tauri::command(async)]
pub(super) fn desktop_theme() -> Option<String> {
    let p = paths().ok()?;
    cachyplay_core::sys::desktop_theme(&p.home).map(str::to_string)
}

#[tauri::command(async)]
pub(super) fn open_url(url: String) -> CmdResult<()> {
    if !(url.starts_with("https://") || url.starts_with("steam://")) {
        return Err("Only web and Steam links can be opened.".into());
    }
    std::process::Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't open the link: {e}"))
}
