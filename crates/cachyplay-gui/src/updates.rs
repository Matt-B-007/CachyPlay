// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for updates.

use super::*;

/* ---------- updates ---------- */

#[tauri::command]
pub(super) async fn update_status(force: Option<bool>) -> CmdResult<update::UpdateStatus> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = paths()?;
        let st = if force.unwrap_or(true) {
            update::check(&p)
        } else {
            update::check_background(&p)
        };
        tray::UPDATE_READY.store(st.available, Ordering::Relaxed);
        // GE-Proton doesn't update itself: look for a new one alongside CachyPlay's own check
        // (at most once a day, only if GE-Proton is installed and the daily check is on).
        if let Ok(c) = ctx(&p) {
            let tools =
                cachyplay_core::compat::installed(&c.steam.root, &c.steam.library_folders());
            cachyplay_core::protonnews::refresh(&p, &tools, force.unwrap_or(true));
        }
        Ok(st)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Dismiss on a notice: hidden until what it's about changes.
#[tauri::command(async)]
pub(super) fn dismiss_notice(id: String, key: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notices::dismiss(&p, &id, &key).map_err(|e| format!("{e:#}"))
}

/// "Show dismissed notices".
#[tauri::command(async)]
pub(super) fn show_dismissed_notices() -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notices::show_all(&p).map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub(super) fn set_channel(channel: update::Channel) -> CmdResult<()> {
    let p = paths()?;
    let mut s = update::Settings::load(&p);
    s.channel = channel;
    s.save(&p).map_err(|e| format!("{e:#}"))
}

#[tauri::command]
pub(super) async fn install_update(to_stable: Option<bool>) -> CmdResult<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = paths()?;
        let status = update::check(&p);
        if let Some(e) = status.error {
            return Err(e);
        }
        let release = if to_stable.unwrap_or(false) {
            status
                .stable_now
                .ok_or("There's no older Stable version to switch to.")?
        } else {
            status
                .latest
                .filter(|_| status.available)
                .ok_or("You already have the newest version.")?
        };
        update::install(&p, &release).map_err(|e| format!("{e:#}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command(async)]
pub(super) fn roll_back() -> CmdResult<String> {
    update::roll_back(&paths()?).map_err(|e| format!("{e:#}"))
}

#[tauri::command(async)]
pub(super) fn restart_app(app: tauri::AppHandle) {
    app.restart();
}
