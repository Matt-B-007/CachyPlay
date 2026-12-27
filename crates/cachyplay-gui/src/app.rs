// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for CachyPlay itself: version, what's new, restore, install and uninstall.

use super::*;

/// Set once at start: no CachyPlay settings existed before this run (a new install).
pub(super) static NEW_INSTALL: AtomicBool = AtomicBool::new(false);
/// Set once at start: the version used before this one, if CachyPlay was just updated.
pub(super) static UPDATED_FROM: OnceLock<Option<String>> = OnceLock::new();

/// `--game <AppID>`: the game's page to open (the crash notice's "Open the game").
pub(super) static OPEN_GAME: OnceLock<String> = OnceLock::new();

/// The game after `--game`, if it looks like an AppID ("1240440", "heroic-Sugar").
pub(super) fn game_argument(args: &[String]) -> Option<String> {
    let i = args.iter().position(|a| a == "--game")?;
    args.get(i + 1)
        .filter(|id| {
            !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .cloned()
}

pub(super) fn app_info() -> serde_json::Value {
    serde_json::json!({
        "new_install": NEW_INSTALL.load(Ordering::Relaxed),
        "updated_from": UPDATED_FROM.get().cloned().flatten(),
        "version": cachyplay_core::VERSION,
        "repo": update::REPO,
        "repo_private": true,
        // The window writes times the way the core does: 12- or 24-hour from the system's language.
        "hour12": cachyplay_core::clock::uses_12_hour(),
        "window_check": WINDOW_CHECK.load(Ordering::Relaxed),
        "open_game": OPEN_GAME.get(),
        "system": {
            "cachyos": SYSTEM.cachyos,
            "name": SYSTEM.name,
        },
    })
}

/// "What's new" in this version, from the changelog built into the app.
pub(super) fn whats_new() -> String {
    update::whats_new(
        include_str!("../../../CHANGELOG.md"),
        cachyplay_core::VERSION,
    )
}

/// "Skip this version" (or None to stop skipping).
pub(super) fn skip_version(tag: Option<String>) -> CmdResult<()> {
    let p = paths()?;
    let mut s = update::Settings::load(&p);
    s.skipped_version = tag;
    s.save(&p).map_err(|e| format!("{e:#}"))
}

/// Open a folder in the file manager.
pub(super) fn open_folder(path: String) -> CmdResult<()> {
    let p = PathBuf::from(&path);
    let dir = if p.is_dir() {
        p
    } else {
        p.parent().map(PathBuf::from).ok_or("no folder")?
    };
    std::process::Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Couldn't open the folder: {e}"))
}

pub(super) fn restore_everything(p: &Paths) -> CmdResult<Vec<String>> {
    restore_everything_with(p, false)
}

/// Restore every managed game; with `keep`, games with settings get them written into Steam.
pub(super) fn restore_everything_with(p: &Paths, keep: bool) -> CmdResult<Vec<String>> {
    let accounts = touched_accounts(p);
    if accounts.is_empty() && !has_compat_switches(p) {
        return Ok(vec![]); // nothing was ever changed; Steam isn't needed
    }
    let mut base = Ctx::for_restore(p.clone()).map_err(|e| format!("{e:#}"))?;
    if let Some(pr) = std::env::var_os("CACHYPLAY_PROC_ROOT") {
        base.proc_root = PathBuf::from(pr); // tests only
    }
    let mut lines = Vec::new();
    for account in accounts {
        let c = base.for_account(&account);
        let kept: std::collections::BTreeMap<String, String> = if keep {
            cachyplay_core::keep::all(&c)
                .into_iter()
                .map(|g| (g.app_id, g.launch_options))
                .collect()
        } else {
            Default::default()
        };
        for app in c.managed_apps() {
            let name = c
                .steam
                .find_game(&app)
                .map(|g| g.name)
                .unwrap_or_else(|| app.clone());
            if let Some(lo) = kept.get(&app) {
                c.keep_settings(&app, lo)
                    .map_err(|e| format!("{name}: {e:#}"))?;
                lines.push(format!("{name}: settings kept in Steam"));
                continue;
            }
            match c.undo(&app) {
                Ok(Outcome::RemovedKeptUserEdits) => {
                    lines.push(format!("{name}: restored (your edits kept)"))
                }
                Ok(_) => lines.push(format!("{name}: restored")),
                Err(e) => return Err(format!("{name}: {e:#}")),
            }
        }
    }
    lines.extend(cachyplay_core::compat::revert_all(&base, keep));
    Ok(lines)
}

pub(super) fn has_compat_switches(p: &Paths) -> bool {
    std::fs::read_dir(p.data.join("compat-tool")).is_ok_and(|mut d| d.next().is_some())
}

pub(super) fn restore_all() -> CmdResult<Vec<String>> {
    restore_everything(&paths()?)
}

pub(super) fn game_settings_all() -> CmdResult<Vec<cachyplay_core::keep::GameSettings>> {
    let p = paths()?;
    Ok(cachyplay_core::keep::all(&ctx(&p)?))
}

pub(super) fn export_settings() -> CmdResult<String> {
    let p = paths()?;
    let games = cachyplay_core::keep::all(&ctx(&p)?);
    let file = p.report_dir().join("CachyPlay game settings.txt");
    cachyplay_core::fsutil::atomic_write(
        &file,
        cachyplay_core::keep::export_text(&games).as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(file.display().to_string())
}

pub(super) fn uninstall(
    remove_backups: bool,
    keep_settings: bool,
    delete_settings: Option<bool>,
) -> CmdResult<String> {
    let p = paths()?;
    let mut saved = None;
    if keep_settings {
        if let Ok(c) = Ctx::for_restore(p.clone()) {
            let games = cachyplay_core::keep::all(&c);
            if !games.is_empty() {
                let file = p.report_dir().join("CachyPlay game settings.txt");
                cachyplay_core::fsutil::atomic_write(
                    &file,
                    cachyplay_core::keep::export_text(&games).as_bytes(),
                )
                .map_err(|e| e.to_string())?;
                saved = Some(file);
            }
        }
    }
    let kept_note = Ctx::for_restore(p.clone())
        .ok()
        .and_then(|c| cachyplay_core::compat::kept_copies_note(&c));
    let restored = restore_everything_with(&p, keep_settings)?;
    install::remove_user_files(&p, remove_backups, delete_settings.unwrap_or(false))
        .map_err(|e| format!("{e:#}"))?;
    let exe = std::env::current_exe().unwrap_or_default();
    let kept = restored
        .iter()
        .filter(|l| l.ends_with("settings kept in Steam"))
        .count();
    let back = restored
        .iter()
        .filter(|l| l.ends_with(": restored") || l.ends_with("(your edits kept)"))
        .count();
    let tools: Vec<&String> = restored
        .iter()
        .filter(|l| l.contains("compatibility tool") || l.contains(": kept on "))
        .collect();
    let count = |n: usize| {
        if n == 1 {
            "1 game".to_string()
        } else {
            format!("{n} games")
        }
    };
    let games = match (kept, back) {
        (0, 0) => "No games needed changes".to_string(),
        (0, b) => format!("Restored {}", count(b)),
        (k, 0) => format!("Kept the working settings of {} in Steam", count(k)),
        (k, b) => format!(
            "Kept the working settings of {} in Steam, restored {}",
            count(k),
            count(b)
        ),
    };
    let mut msg = format!("{games}, and removed CachyPlay's files.");
    for t in tools {
        msg.push_str(&format!(" {t}."));
    }
    if let Some(n) = kept_note {
        msg.push_str(&format!(" {n}"));
    }
    if let Some(f) = saved {
        msg.push_str(&format!(
            " A copy of your game settings is at {}.",
            f.display()
        ));
    }
    if exe.starts_with("/usr") {
        msg.push_str(" Finish by removing the package in a terminal: sudo pacman -Rns cachyplay");
    } else {
        msg.push_str(" You can close this window.");
    }
    Ok(msg)
}

/// Install a downloaded copy (this GUI + the `cachyplay` command next to it) into ~/.local/bin.
pub(super) fn install_self() -> CmdResult<String> {
    let p = paths()?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let cli = exe.with_file_name("cachyplay");
    if !cli.is_file() {
        return Err(
            "The `cachyplay` program must be in the same folder as this app to install it.".into(),
        );
    }
    let bin = install::install_user(&p, &cli).map_err(|e| format!("{e:#}"))?;
    Ok(format!(
        "Installed to {}. You can delete the downloaded folder and open CachyPlay from your app menu.",
        bin.parent().map(|d| d.display().to_string()).unwrap_or_default()
    ))
}
