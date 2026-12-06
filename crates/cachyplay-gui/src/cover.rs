// SPDX-License-Identifier: GPL-3.0-or-later
//! Cover art: the picture Steam keeps for a game in its own cache.

use super::*;

/// The cover picture's file for a Steam game, or None (other launchers, or no picture). Only
/// Steam's cache is looked in; the window shows the file directly, scaled to the size it's shown.
pub(super) fn cover_file(app_id: String) -> CmdResult<Option<String>> {
    if app_id.is_empty() || !app_id.bytes().all(|b| b.is_ascii_digit()) {
        return Ok(None);
    }
    let c = ctx(&paths()?)?;
    Ok(library::cover_art(&c.steam.root, &app_id)
        .filter(|f| std::fs::metadata(f).is_ok_and(|m| m.len() <= 4 * 1024 * 1024))
        .map(|f| f.display().to_string()))
}
