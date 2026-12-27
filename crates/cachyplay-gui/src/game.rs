// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for a game: its details, CachyPlay on or off, Steam, Proton, shader cache, OBS.

use super::*;

pub(super) fn overview() -> CmdResult<Overview> {
    let p = paths()?;
    let c = ctx(&p);
    Ok(library::overview(&p, c.as_ref().map_err(Clone::clone)))
}

pub(super) fn game_detail(app_id: String) -> CmdResult<GameDetail> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    Ok(library::detail(&c, &g, facts()))
}

/// OBS game capture for one game. Turning it on also turns CachyPlay on for the game, since
/// CachyPlay's launch helper is what starts the game through obs-gamecapture.
pub(super) fn set_obs_capture(app_id: String, on: bool) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let mut turned_on = false;
    if on && !c.status(&g).is_ok_and(|s| s.applied) {
        let bin = library::installed_cli(&p)
            .ok_or("CachyPlay isn't installed yet. Use the Install button at the top first.")?;
        c.apply(&g, &bin).map_err(|e| format!("{e:#}"))?;
        turned_on = true;
    }
    cachyplay_core::obs::set_game(&p, &app_id, on).map_err(|e| format!("{e:#}"))?;
    let mut msg = if on {
        format!("OBS game capture is on for {}.", g.name)
    } else if cachyplay_core::obs::load(&p).all {
        format!(
            "Turned off for {} only, but it's still on for every game in Settings.",
            g.name
        )
    } else {
        format!("OBS game capture is off for {}.", g.name)
    };
    if turned_on {
        msg = format!("Turned CachyPlay on for {}. {msg}", g.name);
    }
    if on && !cachyplay_core::obs::installed() {
        msg.push_str(" Install obs-vkcapture first (command in the OBS box).");
    }
    Ok(msg)
}

/// "What happened?" for one start, and/or whether it was online.
pub(super) fn set_run_note(
    app_id: String,
    start: String,
    kind: String,
    online: Option<bool>,
) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notes::set(&p, &app_id, &start, &kind, online).map_err(|e| format!("{e:#}"))?;
    Ok(())
}

/// Record frame times: "next" (the next start only), "every" (every start) or "off".
pub(super) fn set_recording(app_id: String, mode: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::perf::set_mode(&p, &app_id, &mode).map_err(|e| format!("{e:#}"))
}

/// What you saw in one start, in your words.
pub(super) fn set_run_said(app_id: String, start: String, said: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notes::set_said(&p, &app_id, &start, &said).map_err(|e| format!("{e:#}"))
}

/// Note a change you made yourself (outside CachyPlay).
pub(super) fn add_my_change(app_id: String, text: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notes::add_my_change(&p, &app_id, &text).map_err(|e| format!("{e:#}"))
}

/// The game's own settings, as the player writes them.
pub(super) fn set_in_game(app_id: String, text: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notes::set_in_game(&p, &app_id, &text).map_err(|e| format!("{e:#}"))
}

pub(super) fn remove_my_change(app_id: String, at: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notes::remove_my_change(&p, &app_id, &at).map_err(|e| format!("{e:#}"))
}

pub(super) fn set_online_only(app_id: String, on: bool) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::notes::set_online_only(&p, &app_id, on).map_err(|e| format!("{e:#}"))
}

/// "Use the graphics card" for one game (PCs with two graphics chips).
pub(super) fn set_prefer_card(app_id: String, on: bool) -> CmdResult<String> {
    let p = paths()?;
    cachyplay_core::gpus::set_prefer_card(&p, &app_id, on).map_err(|e| format!("{e:#}"))?;
    Ok(if on {
        "The game will use the graphics card the next time it starts.".into()
    } else {
        "The game picks its graphics chip by itself from now on.".into()
    })
}

pub(super) fn set_obs_all(on: bool) -> CmdResult<String> {
    let p = paths()?;
    cachyplay_core::obs::set_all(&p, on).map_err(|e| format!("{e:#}"))?;
    Ok(if on {
        "OBS game capture is on for every game CachyPlay is on for.".into()
    } else {
        "OBS game capture for every game is off. Games you turned it on for one by one keep it."
            .into()
    })
}

/// "Back up now" on the game's save backups.
pub(super) fn backup_saves(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = super::fixes::game_of(&c, &app_id)?;
    let prefix = cachyplay_core::savebackup::prefix_of(&c, &g)
        .ok_or("This game has no Windows files yet, so there are no saves to back up.")?;
    match cachyplay_core::savebackup::backup(&p, &app_id, &prefix, "Backed up by hand")
        .map_err(|e| format!("{e:#}"))?
    {
        Some(b) => Ok(format!(
            "Backed up {} {} ({}).",
            b.files,
            if b.files == 1 { "file" } else { "files" },
            cachyplay_core::oldlogs::size_text(b.bytes)
        )),
        None => Ok("No saves found in the game's Windows user folders.".into()),
    }
}

/// "Restore" on one of the game's save backups (what's there now is backed up first).
pub(super) fn restore_saves(app_id: String, file: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = super::fixes::game_of(&c, &app_id)?;
    let prefix = cachyplay_core::savebackup::prefix_of(&c, &g)
        .ok_or("The game has no Windows files to put the saves into yet. Start it once first.")?;
    let n = cachyplay_core::savebackup::restore(&p, &app_id, &prefix, &file)
        .map_err(|e| format!("{e:#}"))?;
    Ok(format!(
        "Restored {n} {}. What was there before is backed up too.",
        if n == 1 { "file" } else { "files" }
    ))
}

/// A game's Gamescope and upscaler settings, used from its next start.
pub(super) fn set_display(
    app_id: String,
    display: cachyplay_core::gamescope::Display,
) -> CmdResult<String> {
    let p = paths()?;
    cachyplay_core::gamescope::save(&p, &app_id, &display).map_err(|e| format!("{e:#}"))?;
    Ok(if display.is_default() {
        "Display settings off. The game starts as it did before.".into()
    } else {
        "Saved. It's used from the game's next start.".into()
    })
}

pub(super) fn obs_settings() -> CmdResult<serde_json::Value> {
    let p = paths()?;
    let s = cachyplay_core::obs::load(&p);
    Ok(serde_json::json!({
        "all": s.all,
        "installed": cachyplay_core::obs::installed(),
        "install_command": cachyplay_core::obs::INSTALL_COMMAND,
    }))
}

/// "It's frozen: close it": write down that this start froze, then end the game.
pub(super) fn close_frozen(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let playing = c
        .sessions()
        .iter()
        .rev()
        .find(|s| s.app_id == app_id && s.end.is_none())
        .map(|s| cachyplay_core::notes::key(s.start));
    cachyplay_core::frozen::close(&c.proc_root, &app_id, Duration::from_secs(5))
        .map_err(|e| format!("{e:#}"))?;
    if let Some(start) = playing {
        cachyplay_core::notes::set(&p, &app_id, &start, "froze", None)
            .map_err(|e| format!("{e:#}"))?;
    }
    Ok(format!(
        "Closed {}. This start is marked as frozen; open the game's page for what to try next.",
        g.name
    ))
}

/// Force a game to use another compatibility tool (Proton version). Needs Steam closed.
pub(super) fn switch_compat_tool(app_id: String, name: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let tools = cachyplay_core::compat::installed(&c.steam.root, &c.steam.library_folders());
    let t = tools
        .iter()
        .find(|t| t.name == name)
        .ok_or_else(|| format!("{name} isn't installed any more."))?;
    cachyplay_core::compat::switch(&c, &app_id, t).map_err(|e| format!("{e:#}"))?;
    Ok(format!(
        "{} now uses {}. Start it from Steam to try it.",
        g.name, t.display
    ))
}

pub(super) fn undo_compat_tool(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    cachyplay_core::compat::undo(&c, &app_id).map_err(|e| format!("{e:#}"))?;
    Ok("Put the game back on the compatibility tool it used before.".into())
}

/// Everything the app polls every few seconds: Steam's state, a fingerprint of the data the
/// pages are built from (so the app refreshes when a game starts, ends or crashes), and the
/// changes waiting for Steam to close.
#[derive(serde::Serialize, Clone, PartialEq)]
pub(super) struct Live {
    pub(super) steam: cachyplay_core::live::SteamState,
    pub(super) token: String,
    pub(super) waiting: Vec<cachyplay_core::live::Action>,
    /// Results of waiting changes that just ran because Steam closed (shown as messages).
    #[serde(default)]
    pub(super) ran: Vec<String>,
}

pub(super) fn live_status() -> CmdResult<Live> {
    let p = paths()?;
    let c = ctx(&p)?;
    Ok(Live {
        steam: cachyplay_core::live::steam_state(&c.proc_root),
        token: cachyplay_core::live::token(&c),
        waiting: cachyplay_core::live::queue(&p),
        ran: vec![],
    })
}

/// "Keep this fix in Steam": write the fix into Steam's launch options, CachyPlay off for the game.
pub(super) fn keep_in_steam(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let _ = cachyplay_core::live::cancel(&p, &app_id);
    cachyplay_core::keep::keep_in_steam_here(&c, &g).map_err(|e| format!("{e:#}"))
}

pub(super) fn undo_keep_in_steam(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let _ = cachyplay_core::live::cancel(&p, &app_id);
    cachyplay_core::keep::undo_keep_in_steam(&c, &g).map_err(|e| format!("{e:#}"))
}

/// "Turn CachyPlay on for new games": names of the games it was just turned on for.
pub(super) fn auto_enable_new() -> CmdResult<Vec<String>> {
    let p = paths()?;
    if !update::Settings::load(&p).auto_on_new {
        return Ok(vec![]);
    }
    let c = ctx(&p)?;
    Ok(library::auto_enable_new(&c))
}

/// A desktop notification (used when a test run reaches its clean-run length).
pub(super) fn desktop_notice(title: String, body: String) {
    tray::notify(&title, &body);
}

/// Save a change to run once Steam closes.
pub(super) fn queue_action(action: cachyplay_core::live::Action) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let name = c
        .steam
        .find_game(action.app_id())
        .map(|g| g.name)
        .unwrap_or_else(|| action.app_id().to_string());
    let what = action.describe(&name);
    cachyplay_core::live::enqueue(&p, action).map_err(|e| format!("{e:#}"))?;
    Ok(format!(
        "{what}: waiting for Steam to close. It happens by itself the moment Steam exits."
    ))
}

pub(super) fn cancel_waiting(app_id: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::live::cancel(&p, &app_id).map_err(|e| format!("{e:#}"))
}

/// Ask Steam to quit properly (the same as Steam → Exit).
pub(super) fn close_steam() -> CmdResult<String> {
    std::process::Command::new("steam")
        .arg("-shutdown")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Couldn't ask Steam to close ({e}). Use Steam → Exit instead."))?;
    Ok("Asked Steam to close. Waiting changes run as soon as it has.".into())
}

/// Before "Apply now": a game that would be cut off, or downloads that would pause.
pub(super) fn steam_busy() -> CmdResult<cachyplay_core::live::SteamBusy> {
    let p = paths()?;
    let c = ctx(&p)?;
    Ok(cachyplay_core::live::steam_busy(&c))
}

/// "Apply now (restarts Steam)": close Steam, let the waiting changes run (the watcher does that
/// when Steam closes), then open Steam again.
pub(super) fn apply_now() -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    if let Some(game) = cachyplay_core::live::steam_busy(&c).playing {
        return Err(format!(
            "{game} is running. Quit it first: restarting Steam would close it."
        ));
    }
    super::watch::reopen_steam_after_close();
    if let Err(e) = close_steam() {
        super::watch::cancel_reopen();
        return Err(e);
    }
    Ok("Restarting Steam: closing it, making the waiting changes, then opening it again.".into())
}

pub(super) fn open_steam() -> CmdResult<String> {
    let started = std::process::Command::new("setsid")
        .args(["-f", "steam"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .or_else(|_| {
            std::process::Command::new("steam")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
        });
    started.map_err(|e| format!("Couldn't start Steam ({e})."))?;
    Ok("Starting Steam.".into())
}

pub(super) fn reset_shader_cache(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    cachyplay_core::shadercache::reset(&c, &g).map_err(|e| format!("{e:#}"))?;
    let _ = cachyplay_core::fixes::apply(
        &p,
        &app_id,
        cachyplay_core::fixes::Fix {
            id: "shader_cache".into(),
            label: "Fresh shader cache".into(),
            ..Default::default()
        },
    );
    Ok(format!("Moved {}'s shader cache aside. Steam rebuilds it on the next start (expect a little stutter at first). Undo puts the old one back.", g.name))
}

pub(super) fn undo_shader_cache(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    cachyplay_core::shadercache::undo(&c, &g).map_err(|e| format!("{e:#}"))?;
    let _ = cachyplay_core::fixes::remove(&p, &app_id, "shader_cache");
    Ok(format!("Put {}'s old shader cache back.", g.name))
}

/// "Try these settings" for one game.
pub(super) fn set_your_settings(app_id: String, text: String) -> CmdResult<String> {
    let p = paths()?;
    Ok(match cachyplay_core::fixes::set_your_settings(&p, &app_id, &text).map_err(|e| format!("{e:#}"))? {
        Some(_) => "Saved. They're used the next time the game starts (CachyPlay must be on for the game).".into(),
        None => "Your settings for this game were removed.".into(),
    })
}

pub(super) fn set_enabled(app_id: String, enabled: bool) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let _ = cachyplay_core::live::cancel(&p, &app_id);
    if enabled {
        let bin = library::installed_cli(&p)
            .ok_or("CachyPlay isn't installed yet. Use the Install button at the top first.")?;
        match c.apply(&g, &bin).map_err(|e| format!("{e:#}"))? {
            Outcome::AlreadyApplied => Ok(format!("CachyPlay was already on for {}.", g.name)),
            _ => Ok(format!(
                "CachyPlay is on for {}. Start it from {} as usual.",
                g.name,
                match cachyplay_core::launchers::store_of(&app_id) {
                    cachyplay_core::launchers::Store::Heroic => "Heroic",
                    cachyplay_core::launchers::Store::Lutris => "Lutris",
                    cachyplay_core::launchers::Store::Steam => "Steam",
                }
            )),
        }
    } else {
        Ok(match c.undo(&app_id).map_err(|e| format!("{e:#}"))? {
            Outcome::Restored
                if cachyplay_core::keep::kept_in_steam(&p, &app_id).is_some_and(|k| {
                    c.launch_options(&app_id)
                        .ok()
                        .flatten()
                        .is_some_and(|o| o.trim() == k.after.trim())
                }) =>
            {
                format!(
                    "CachyPlay is off for {}. The fix stays in Steam's launch options.",
                    g.name
                )
            }
            Outcome::Restored if cachyplay_core::launchers::is_other(&app_id) => format!(
                "CachyPlay is off for {}. Your own settings in the launcher were kept.",
                g.name
            ),
            Outcome::Restored => format!(
                "CachyPlay is off for {}. Original launch options restored.",
                g.name
            ),
            Outcome::RemovedKeptUserEdits => format!(
                "CachyPlay is off for {}. Your own edits in Steam were kept.",
                g.name
            ),
            _ => format!("CachyPlay wasn't on for {}.", g.name),
        })
    }
}
