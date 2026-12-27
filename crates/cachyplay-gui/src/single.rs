// SPDX-License-Identifier: GPL-3.0-or-later
//! One CachyPlay window at a time: starting it again brings the open window to the front.

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;

fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!(
                "cachyplay-{}",
                std::env::var("USER").unwrap_or_default()
            ))
        });
    let _ = std::fs::create_dir_all(&dir);
    dir.join("cachyplay-gui.socket")
}

/// True when another copy is running: it was asked to show its window, and this one should exit.
pub fn hand_over() -> bool {
    match UnixStream::connect(socket_path()) {
        Ok(mut s) => {
            // The menu that started this copy gave it an activation token: pass it on, so the
            // open window may come to the front on Wayland.
            let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
            let line = match crate::app::OPEN_GAME.get() {
                Some(id) => format!("game {id} {token}\n"),
                None => format!("show {token}\n"),
            };
            let _ = s.write_all(line.as_bytes());
            true
        }
        Err(_) => false,
    }
}

/// Become the copy that stays: a later start connects here and the window comes to the front.
pub fn listen() {
    let path = socket_path();
    let _ = std::fs::remove_file(&path); // left over after a crash
    let Ok(listener) = UnixListener::bind(&path) else {
        return;
    };
    let _ = std::thread::Builder::new()
        .name("single".into())
        .spawn(move || {
            for conn in listener.incoming().flatten() {
                let mut line = String::new();
                let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(conn), &mut line);
                if let Some(rest) = line.trim().strip_prefix("game ") {
                    let (id, token) = rest.split_once(' ').unwrap_or((rest, ""));
                    crate::shell::emit(
                        "show-game",
                        serde_json::json!({ "app_id": id, "token": token.trim() }),
                    );
                    continue;
                }
                let token = line
                    .trim()
                    .strip_prefix("show")
                    .map(str::trim)
                    .unwrap_or_default();
                crate::shell::show_window_with((!token.is_empty()).then(|| token.to_string()));
            }
        });
}

pub fn release() {
    let _ = std::fs::remove_file(socket_path());
}
