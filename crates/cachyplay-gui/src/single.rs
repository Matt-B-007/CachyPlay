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
            let _ = s.write_all(b"show\n");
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
            for conn in listener.incoming() {
                if conn.is_ok() {
                    crate::shell::show_window();
                }
            }
        });
}

pub fn release() {
    let _ = std::fs::remove_file(socket_path());
}
