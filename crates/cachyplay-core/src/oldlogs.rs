// SPDX-License-Identifier: GPL-3.0-or-later
//! Proton's detailed logs left in the home folder. With PROTON_LOG=1 in a game's launch options,
//! Proton writes steam-<AppID>.log (or steam-<AppID>-<build>.log) to the home folder and adds to it
//! every start; they reach gigabytes. CachyPlay's own detailed logs go to its own folder, so these
//! come from starts without it. The PC check lists them; deleting is the player's choice.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Smaller than this isn't worth mentioning.
pub const WORTH_MENTIONING: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct OldLog {
    pub path: PathBuf,
    pub name: String,
    pub bytes: u64,
    /// Unix time of the last write.
    pub modified: Option<i64>,
}

/// "steam-1240440.log", "steam-1240440-cachyos-11.0-20261015-slr.log": Proton's name for them.
fn is_proton_log(name: &str) -> bool {
    name.strip_prefix("steam-")
        .and_then(|r| r.strip_suffix(".log"))
        .is_some_and(|r| {
            r.split('-')
                .next()
                .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// Proton logs in the top of the home folder, biggest first.
pub fn find(home: &Path) -> Vec<OldLog> {
    let mut out: Vec<OldLog> = fs::read_dir(home)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !is_proton_log(&name) {
                return None;
            }
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            Some(OldLog {
                path: e.path(),
                name,
                bytes: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                    .and_then(|d| i64::try_from(d.as_secs()).ok()),
            })
        })
        .collect();
    out.sort_by_key(|l| std::cmp::Reverse(l.bytes));
    out
}

/// Delete them. Only files `find` lists are touched, whatever else is asked.
pub fn delete(home: &Path) -> (u64, Vec<String>) {
    let mut freed = 0;
    let mut failed = Vec::new();
    for l in find(home) {
        match fs::remove_file(&l.path) {
            Ok(()) => freed += l.bytes,
            Err(e) => failed.push(format!("{}: {e}", l.name)),
        }
    }
    (freed, failed)
}

/// "1.3 GB", "59 MB".
pub fn size_text(bytes: u64) -> String {
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0)
    } else {
        format!("{:.0} MB", mb.max(1.0))
    }
}

/// The PC check's item, when the logs add up to enough to mention.
pub fn check(home: &Path) -> Option<crate::pccheck::Check> {
    let logs = find(home);
    let total: u64 = logs.iter().map(|l| l.bytes).sum();
    if total < WORTH_MENTIONING {
        return None;
    }
    let list = logs
        .iter()
        .map(|l| {
            let day = l
                .modified
                .and_then(crate::clock::from_unix)
                .map(|t| format!(", {}", t.strftime("%b %-d")))
                .unwrap_or_default();
            format!("{} ({}{day})", l.name, size_text(l.bytes))
        })
        .collect::<Vec<_>>()
        .join(", ");
    let mut c = crate::pccheck::Check {
        id: "old_proton_logs".into(),
        title: format!("Old Proton logs in your home folder ({})", size_text(total)),
        level: crate::pccheck::Level::Warn,
        detail: format!(
            "{list}. Proton writes these when PROTON_LOG=1 is in a game's launch options, and adds to them every start. They're only needed while you're reporting a problem; delete them if you aren't."
        ),
        command: None,
        action: Some("delete_proton_logs".into()),
    };
    c.detail
        .push_str(" CachyPlay's own detailed logs are kept in its folder and aren't among them.");
    Some(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_and_deletes_only_proton_logs() {
        let dir = tempfile::tempdir().unwrap();
        let h = dir.path();
        let big = vec![0u8; (WORTH_MENTIONING / 2 + 1) as usize];
        fs::write(h.join("steam-1240440.log"), &big).unwrap();
        fs::write(h.join("steam-1240440-cachyos-11.0-20261015-slr.log"), &big).unwrap();
        // Not Proton's: kept.
        fs::write(h.join("steam-notes.log"), "x").unwrap();
        fs::write(h.join("my.log"), "x").unwrap();
        fs::create_dir_all(h.join("steam-5335510.log")).unwrap();
        let found = find(h);
        assert_eq!(found.len(), 2);
        let c = check(h).expect("over the size worth mentioning");
        assert!(
            c.title.starts_with("Old Proton logs in your home folder ("),
            "{}",
            c.title
        );
        assert!(c.detail.contains("steam-1240440.log"), "{}", c.detail);
        assert_eq!(c.action.as_deref(), Some("delete_proton_logs"));
        let (freed, failed) = delete(h);
        assert!(failed.is_empty());
        assert_eq!(freed, 2 * big.len() as u64);
        assert!(find(h).is_empty());
        assert!(h.join("steam-notes.log").exists() && h.join("my.log").exists());
        assert!(check(h).is_none());
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(size_text(59 * 1024 * 1024), "59 MB");
        assert_eq!(size_text(1_400_000_000), "1.3 GB");
    }
}
