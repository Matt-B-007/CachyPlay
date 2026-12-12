// SPDX-License-Identifier: GPL-3.0-or-later
//! Going back to the previous version, and the history of updates and rollbacks.

use super::*;

pub(super) fn prev_path(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".prev");
    PathBuf::from(s)
}

/// Go back to the version installed before the last update.
pub fn roll_back(paths: &Paths) -> Result<String> {
    let bin = paths.user_bin();
    let gui = bin.with_file_name(GUI_BIN);
    let mut restored = false;
    for target in [bin, gui] {
        let prev = prev_path(&target);
        if prev.is_file() {
            atomic_write(&target, &fs::read(&prev)?)?;
            fs::set_permissions(&target, fs::Permissions::from_mode(0o755))?;
            fs::remove_file(&prev)?;
            restored = true;
        }
    }
    if !restored {
        bail!("There's no previous version to go back to.");
    }
    note_history(
        paths,
        &format!("went back from {} to the previous version", crate::VERSION),
    );
    Ok("Went back to the previous version. Restart CachyPlay to use it.".into())
}

pub(super) fn history_file(paths: &Paths) -> PathBuf {
    paths.data.join("update-history.log")
}

/// One line per update or rollback, kept short (the newest 50), for bug reports.
pub(super) fn note_history(paths: &Paths, what: &str) {
    let mut lines = history(paths);
    lines.push(format!("{} {what}", crate::clock::now_rfc3339_secs()));
    let keep = lines.len().saturating_sub(50);
    let _ = atomic_write(
        &history_file(paths),
        (lines[keep..].join("\n") + "\n").as_bytes(),
    );
}

/// Updates and rollbacks, oldest first ("2026-12-06T10:30:00-08:00 updated 0.1.0-beta.40 →
/// v0.1.0-beta.41").
pub fn history(paths: &Paths) -> Vec<String> {
    fs::read_to_string(history_file(paths))
        .map(|t| {
            t.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn prev_files(paths: &Paths) -> Vec<PathBuf> {
    let bin = paths.user_bin();
    [prev_path(&bin), prev_path(&bin.with_file_name(GUI_BIN))]
        .into_iter()
        .filter(|p| p.exists())
        .collect()
}

pub(super) fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let rd = fs::read_dir(dir).ok()?;
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n == name) {
            return Some(p);
        }
    }
    None
}
