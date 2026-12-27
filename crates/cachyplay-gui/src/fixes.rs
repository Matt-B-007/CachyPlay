// SPDX-License-Identifier: GPL-3.0-or-later
//! Window commands for suggested fixes, the game page's insights, the PC check and Windows files.

use super::*;

/* ---------- suggested fixes ---------- */

pub(super) fn apply_fix(app_id: String, id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let bin = library::installed_cli(&p);
    cachyplay_core::advice::apply_suggestion(&c, &g, &id, bin.as_deref())
        .map_err(|e| format!("{e:#}"))
}

/// Undo one applied change, saying why: "worse" or "didnt_help" rule it out for this game,
/// "testing" doesn't.
pub(super) fn undo_change(app_id: String, id: String, reason: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let reason = Some(reason.as_str()).filter(|r| ["worse", "didnt_help", "testing"].contains(r));
    // What CachyPlay saw fail is written down before the change goes, so it stays ruled out.
    if let Ok(g) = game_of(&c, &app_id) {
        cachyplay_core::advice::settle(&c, &g);
    }
    // A change that was on when the game crashed stays crossed off, whatever the reason given.
    let crashes: Vec<_> = game_of(&c, &app_id)
        .map(|g| {
            cachyplay_core::advice::gather(&c, &g, &cachyplay_core::evidence::kernel_logs())
                .events
                .iter()
                .filter(|e| e.app_id.as_deref() == Some(app_id.as_str()))
                .map(|e| e.at)
                .collect()
        })
        .unwrap_or_default();
    let ruled_before = cachyplay_core::tries::load(&p, &app_id)
        .ruled_out(&id)
        .is_some();
    let _ = cachyplay_core::tries::record_off_after(&p, &app_id, &id, reason, &crashes);
    let crossed_off = !ruled_before
        && cachyplay_core::tries::load(&p, &app_id)
            .ruled_out(&id)
            .is_some();
    let msg = if id.starts_with("proton:") {
        // A game set to CachyPlay in Steam goes back at once; otherwise Steam has to be closed.
        if !cachyplay_core::compat::via_cachyplay(&c, &app_id)
            && cachyplay_core::live::steam_state(&c.proc_root)
                != cachyplay_core::live::SteamState::Closed
        {
            let g = game_of(&c, &app_id)?;
            let what = cachyplay_core::live::Action::UndoTool {
                app_id: app_id.clone(),
            };
            cachyplay_core::live::enqueue(&p, what).map_err(|e| format!("{e:#}"))?;
            return Ok(format!(
                "{}'s Proton version goes back when Steam closes.",
                g.name
            ));
        }
        cachyplay_core::compat::undo(&c, &app_id).map_err(|e| format!("{e:#}"))?;
        "Proton version put back.".to_string()
    } else if id == "shader_cache" {
        let g = game_of(&c, &app_id)?;
        if cachyplay_core::shadercache::has_aside(&g) {
            cachyplay_core::shadercache::undo(&c, &g).map_err(|e| format!("{e:#}"))?;
        }
        cachyplay_core::fixes::remove(&p, &app_id, &id).map_err(|e| format!("{e:#}"))?;
        "Old shader cache put back.".to_string()
    } else {
        cachyplay_core::fixes::remove(&p, &app_id, &id).map_err(|e| format!("{e:#}"))?;
        "Undone. The game starts without it next time.".to_string()
    };
    Ok(if crossed_off {
        format!("{msg} It's crossed off for this game.")
    } else {
        msg
    })
}

/// "Try again": offer a ruled-out change once more.
pub(super) fn try_again(app_id: String, id: String) -> CmdResult<()> {
    let p = paths()?;
    cachyplay_core::tries::try_again(&p, &app_id, &id).map_err(|e| format!("{e:#}"))
}

/* ---------- game page: summary, fixes, history, help ---------- */

pub(super) fn game_of(c: &Ctx, app_id: &str) -> CmdResult<cachyplay_core::steam::Game> {
    c.steam
        .find_game(app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))
}

pub(super) fn game_insights(app_id: String) -> CmdResult<cachyplay_core::advice::Insights> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    Ok(cachyplay_core::advice::insights(&c, &g))
}

/// "Fix it": apply the suggestion the summary picked (a fix or a Proton switch).
pub(super) fn fix_it(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    let ins = cachyplay_core::advice::insights(&c, &g);
    let Some(id) = ins.summary.fix_id.clone() else {
        return Err(
            "There's nothing CachyPlay can change with one click for this game right now.".into(),
        );
    };
    let s = ins
        .suggestions
        .iter()
        .find(|s| s.id == id)
        .ok_or("That suggestion is gone; refresh and try again.")?;
    if let Some(tool) = &s.switch_tool {
        cachyplay_core::compat::switch(&c, &app_id, tool).map_err(|e| format!("{e:#}"))?;
        return Ok(format!(
            "Switched {} to {}. Start it from Steam to try it; CachyPlay will ask if it worked.",
            g.name, tool.display
        ));
    }
    let bin = library::installed_cli(&p);
    cachyplay_core::advice::apply_suggestion(&c, &g, &id, bin.as_deref())
        .map(|m| format!("{m} CachyPlay will ask if it worked after you play."))
        .map_err(|e| format!("{e:#}"))
}

/// The answer to "Did it work?".
pub(super) fn set_verdict(app_id: String, id: String, worked: bool) -> CmdResult<String> {
    let p = paths()?;
    cachyplay_core::fixes::set_verdict(&p, &app_id, &id, worked).map_err(|e| format!("{e:#}"))?;
    Ok(if worked {
        "Great, noted. This fix stays on.".into()
    } else {
        "Noted. Try the next suggestion, or undo this one.".into()
    })
}

pub(super) fn pc_check() -> CmdResult<Vec<cachyplay_core::pccheck::Check>> {
    let p = paths()?;
    let libraries = ctx(&p)
        .map(|c| c.steam.library_folders())
        .unwrap_or_default();
    let mut checks =
        cachyplay_core::pccheck::pc_checks(&cachyplay_core::pccheck::Root::system(), &libraries);
    checks.extend(cachyplay_core::oldlogs::check(&p.home));
    checks.extend(cachyplay_core::gamescope::check(
        &p,
        cachyplay_core::gamescope::installed(),
    ));
    Ok(checks)
}

/// "Check this game": everything read again, with one answer.
pub(super) fn check_game(app_id: String) -> CmdResult<cachyplay_core::checkup::Checkup> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = c
        .steam
        .find_game(&app_id)
        .ok_or_else(|| format!("Game {app_id} is not installed"))?;
    let problems: Vec<String> = pc_check()?
        .into_iter()
        .filter(|x| x.level == cachyplay_core::pccheck::Level::Bad)
        .map(|x| x.title)
        .collect();
    Ok(cachyplay_core::checkup::run(&c, &g, &problems))
}

/// "Delete them" on the PC check's old Proton logs (the window asks first).
pub(super) fn delete_proton_logs() -> CmdResult<String> {
    let p = paths()?;
    let (freed, failed) = cachyplay_core::oldlogs::delete(&p.home);
    if failed.is_empty() {
        Ok(format!(
            "Deleted the old Proton logs ({} freed).",
            cachyplay_core::oldlogs::size_text(freed)
        ))
    } else {
        Err(format!("Some couldn't be deleted: {}", failed.join("; ")))
    }
}

pub(super) fn self_test() -> CmdResult<Vec<cachyplay_core::pccheck::Check>> {
    Ok(cachyplay_core::pccheck::self_test(&paths()?))
}

pub(super) fn reset_prefix(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    cachyplay_core::prefix::reset(&c, &g).map_err(|e| format!("{e:#}"))?;
    Ok(format!("{}'s Windows files were set aside. Steam makes fresh ones the next time you start it. Undo puts the old ones back.", g.name))
}

pub(super) fn undo_prefix_reset(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    cachyplay_core::prefix::undo(&c, &g).map_err(|e| format!("{e:#}"))?;
    Ok(format!("Put {}'s earlier Windows files back.", g.name))
}

pub(super) fn delete_kept_prefixes(app_id: String) -> CmdResult<String> {
    let p = paths()?;
    let c = ctx(&p)?;
    let g = game_of(&c, &app_id)?;
    let freed = cachyplay_core::prefix::delete_kept(&c, &g).map_err(|e| format!("{e:#}"))?;
    Ok(format!(
        "Deleted the old copies of {}'s Windows files and freed {}.",
        g.name,
        cachyplay_core::prefix::human_size(freed)
    ))
}

pub(super) fn protondb_rating(app_id: String) -> CmdResult<Option<serde_json::Value>> {
    let p = paths()?;
    if !update::Settings::load(&p).protondb {
        return Ok(None);
    }
    Ok(cachyplay_core::protondb::rating(&p, &app_id).map(|r| {
            serde_json::json!({"tier": r.tier, "trending": r.trending, "reports": r.reports, "meaning": r.meaning(),
                "url": format!("https://www.protondb.com/app/{app_id}")})
        }))
}
