// SPDX-License-Identifier: GPL-3.0-or-later
//! Starting CachyPlay again after it closes (after an update, Undo update, or a setting that needs
//! a restart).
//!
//! An update swaps the program file while the old copy runs. Linux then reports the running
//! copy's own path as ".../cachyplay-gui (deleted)", which doesn't exist, so starting "myself"
//! fails. The real path is that name without " (deleted)", where the new version now is.

use std::path::{Path, PathBuf};

const DELETED: &str = " (deleted)";

/// The program to start: the running copy's path (without " (deleted)") when a file is there,
/// otherwise the installed one.
pub fn target(current: Option<PathBuf>, installed: &Path) -> Option<PathBuf> {
    let current = current.map(|p| {
        let s = p.to_string_lossy();
        match s.strip_suffix(DELETED) {
            Some(real) => PathBuf::from(real),
            None => p,
        }
    });
    current
        .filter(|p| p.is_file())
        .or_else(|| installed.is_file().then(|| installed.to_path_buf()))
}

/// Start CachyPlay again. On failure, say so in the log and on the desktop, so it doesn't just
/// vanish.
pub fn start_again() {
    let installed = cachyplay_core::paths::Paths::from_env()
        .map(|p| p.user_bin().with_file_name("cachyplay-gui"))
        .unwrap_or_default();
    let why = match target(std::env::current_exe().ok(), &installed) {
        Some(exe) => match std::process::Command::new(&exe).spawn() {
            Ok(_) => return,
            Err(e) => format!("couldn't start {}: {e}", exe.display()),
        },
        None => "couldn't find the program to start".to_string(),
    };
    crate::shell::log(&format!("restart: {why}"));
    crate::tray::notify(
        "CachyPlay didn't reopen",
        "Open it again from the app menu. Any update it was installing is in place.",
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Swap the program the way an update does (write a new file, rename it over the old one)
    /// while a copy of it is running, and check the restart finds the new file.
    #[test]
    fn restart_finds_the_program_after_an_update_swapped_it() {
        let t = tempfile::tempdir().unwrap();
        let prog = t.path().join("prog");
        fs::copy("/bin/sleep", &prog).unwrap();
        let mut child = std::process::Command::new(&prog).arg("30").spawn().unwrap();
        let fresh = t.path().join("prog.new");
        fs::copy("/bin/sleep", &fresh).unwrap();
        fs::rename(&fresh, &prog).unwrap();
        let seen = fs::read_link(format!("/proc/{}/exe", child.id())).unwrap();
        let _ = child.kill();
        let _ = child.wait();
        assert!(seen.to_string_lossy().ends_with(" (deleted)"), "{seen:?}");
        assert_eq!(
            target(Some(seen), Path::new("/nowhere")),
            Some(prog.clone())
        );
    }

    #[test]
    fn falls_back_to_the_installed_program() {
        let t = tempfile::tempdir().unwrap();
        let installed = t.path().join("cachyplay-gui");
        assert_eq!(
            target(Some(t.path().join("gone (deleted)")), &installed),
            None
        );
        fs::write(&installed, "").unwrap();
        assert_eq!(
            target(Some(t.path().join("gone (deleted)")), &installed),
            Some(installed.clone())
        );
        assert_eq!(target(None, &installed), Some(installed));
    }
}
