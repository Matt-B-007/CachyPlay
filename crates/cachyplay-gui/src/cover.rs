// SPDX-License-Identifier: GPL-3.0-or-later
//! Cover art through cover://localhost/<appid>.

use super::*;

/* ---------- cover art through cover://localhost/<appid> ---------- */

/// Serves only the cover images CachyPlay finds for a game in Steam's own cache; nothing else on
/// disk can be reached through this link.
pub(super) fn cover_response(path: &str) -> tauri::http::Response<Vec<u8>> {
    let not_found = || {
        tauri::http::Response::builder()
            .status(404)
            .body(Vec::new())
            .unwrap_or_default()
    };
    let app_id = path.trim_matches('/');
    if app_id.is_empty() || !app_id.bytes().all(|b| b.is_ascii_digit()) {
        return not_found();
    }
    let Some(file) = paths()
        .ok()
        .and_then(|p| ctx(&p).ok())
        .and_then(|c| library::cover_art(&c.steam.root, app_id))
    else {
        return not_found();
    };
    let Ok(bytes) = std::fs::read(&file) else {
        return not_found();
    };
    if bytes.len() > 4 * 1024 * 1024 {
        return not_found();
    }
    let mime = if file.extension().is_some_and(|e| e == "png") {
        "image/png"
    } else {
        "image/jpeg"
    };
    tauri::http::Response::builder()
        .header("Content-Type", mime)
        // Lets the window shrink the picture in a canvas (covers only; nothing private).
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "max-age=3600")
        .body(bytes)
        .unwrap_or_else(|_| not_found())
}
