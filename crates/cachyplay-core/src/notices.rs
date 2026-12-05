// SPDX-License-Identifier: GPL-3.0-or-later
//! Notices the player dismissed. Each notice has an id ("ge-proton", "missing:1234") and a key
//! that says what it was about (the GE-Proton release, the Proton that went missing, which games
//! crashed). A dismissed notice stays hidden, across restarts, until its key changes: something
//! new happened. "Show dismissed notices" brings them all back.

use crate::paths::Paths;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn file(paths: &Paths) -> PathBuf {
    paths.state.join("dismissed-notices.json")
}

/// Before beta.34 only the GE-Proton notice could be hidden, in a file of its own.
fn old_ge_file(paths: &Paths) -> PathBuf {
    paths.state.join("ge-proton-dismissed")
}

/// Every dismissed notice: id → the key it had when dismissed.
pub fn load(paths: &Paths) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> =
        crate::manage::read_json(&file(paths)).unwrap_or_default();
    if let Ok(tag) = fs::read_to_string(old_ge_file(paths)) {
        let tag = tag.trim();
        if !tag.is_empty() {
            out.entry("ge-proton".into())
                .or_insert_with(|| tag.to_string());
        }
    }
    out
}

/// Hide a notice until its key changes.
pub fn dismiss(paths: &Paths, id: &str, key: &str) -> anyhow::Result<()> {
    let mut all = load(paths);
    all.insert(id.to_string(), key.to_string());
    fs::create_dir_all(&paths.state)?;
    crate::manage::write_json(&file(paths), &all)?;
    let _ = fs::remove_file(old_ge_file(paths));
    Ok(())
}

/// "Show dismissed notices": forget every dismissal.
pub fn show_all(paths: &Paths) -> anyhow::Result<()> {
    for f in [file(paths), old_ge_file(paths)] {
        match fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dismissals_last_and_can_be_undone() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(dir.path());
        assert!(load(&p).is_empty());
        dismiss(&p, "ge-proton", "GE-Proton11-16").unwrap();
        dismiss(&p, "missing:7", "GE-Proton9-1").unwrap();
        // Read back as a restart would.
        let got = load(&p);
        assert_eq!(
            got.get("ge-proton").map(String::as_str),
            Some("GE-Proton11-16")
        );
        assert_eq!(got.len(), 2);
        // A newer key replaces the old one.
        dismiss(&p, "ge-proton", "GE-Proton11-17").unwrap();
        assert_eq!(load(&p)["ge-proton"], "GE-Proton11-17");
        show_all(&p).unwrap();
        assert!(load(&p).is_empty());
    }

    #[test]
    fn the_old_ge_proton_dismissal_carries_over() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(dir.path());
        fs::create_dir_all(&p.state).unwrap();
        fs::write(old_ge_file(&p), "GE-Proton11-15\n").unwrap();
        assert_eq!(load(&p)["ge-proton"], "GE-Proton11-15");
        show_all(&p).unwrap();
        assert!(load(&p).is_empty());
    }
}
