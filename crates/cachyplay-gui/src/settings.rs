// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for CachyPlay's settings.

use super::*;

#[tauri::command(async)]
pub(super) fn app_settings() -> CmdResult<update::Settings> {
    Ok(update::Settings::load(&paths()?))
}

/// Change one setting: "protondb", "big_screen", "daily_check", "tour_seen", "tray" (true/false)
/// or "theme".
/// The experimental compatibility tool: whether it's in Steam's folder, and which games use it.
#[derive(serde::Serialize)]
pub(super) struct CompatToolState {
    on: bool,
    installed: bool,
    games: Vec<String>,
}

#[tauri::command(async)]
pub(super) fn compat_tool_state() -> CmdResult<CompatToolState> {
    let p = paths()?;
    let c = ctx(&p)?;
    let names: Vec<String> = cachyplay_core::compattool::games_using(&c.steam.compat_mapping())
        .iter()
        .filter_map(|id| c.steam.find_game(id).map(|g| g.name))
        .collect();
    Ok(CompatToolState {
        on: update::Settings::load(&p).compat_tool,
        installed: cachyplay_core::compattool::is_installed(&c.steam.root),
        games: names,
    })
}

/// Put CachyPlay in Steam's compatibility tools (or take it out). Steam lists it after its next
/// start. Taking it out is refused while games are still set to it.
#[tauri::command(async)]
pub(super) fn set_compat_tool(on: bool) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    if on {
        let bin = library::installed_cli(&p)
            .ok_or("CachyPlay isn't installed yet. Use the Install button at the top first.")?;
        cachyplay_core::compattool::install(&c.steam.root, &bin).map_err(|e| format!("{e:#}"))?;
    } else {
        let using = cachyplay_core::compattool::games_using(&c.steam.compat_mapping());
        if !using.is_empty() {
            let names: Vec<String> = using
                .iter()
                .filter_map(|id| c.steam.find_game(id).map(|g| g.name))
                .collect();
            return Err(format!(
                "{} {} still set to CachyPlay in Steam. Pick a Proton for {} in Steam (Properties > Compatibility) first.",
                names.join(", "),
                if names.len() == 1 { "is" } else { "are" },
                if names.len() == 1 { "it" } else { "them" }
            ));
        }
        cachyplay_core::compattool::uninstall(&c.steam.root).map_err(|e| format!("{e:#}"))?;
    }
    let mut s = update::Settings::load(&p);
    s.compat_tool = on;
    s.save(&p).map_err(|e| format!("{e:#}"))?;
    Ok(if on {
        "CachyPlay is now a Steam compatibility tool. Restart Steam once so it lists it, then pick CachyPlay in a game's Properties > Compatibility.".into()
    } else {
        "CachyPlay is no longer a Steam compatibility tool.".into()
    })
}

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

/// Whether the tray icon's library is installed, and the command that installs it.
#[tauri::command]
pub(super) fn tray_library() -> (bool, &'static str) {
    (
        cachyplay_core::library::tray_library_installed(),
        cachyplay_core::library::TRAY_INSTALL,
    )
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
