// SPDX-License-Identifier: GPL-3.0-or-later
//! Save backups: the game's Windows user folders inside its Proton (or Wine) prefix, where most
//! games keep their saves (Documents, Saved Games, AppData). CachyPlay makes one before changes
//! that can lose them (resetting the game's Windows files, switching Proton), and whenever you
//! press "Back up now". Restoring makes a backup of what's there first, so it can be undone too.
//! Backups are zips in CachyPlay's data folder; the newest few per game are kept.

use crate::paths::Paths;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// How many backups to keep per game.
const KEEP: usize = 5;
/// A single file this big is left out (a cache or a video, not a save).
const MAX_FILE: u64 = 512 * 1024 * 1024;
/// More than this in all: not backed up (it's mostly not saves), and the player is told.
const MAX_TOTAL: u64 = 3 * 1024 * 1024 * 1024;

/// Folders under a Windows user folder that hold saves.
const SAVE_DIRS: [&str; 5] = [
    "Documents",
    "Saved Games",
    "AppData/Roaming",
    "AppData/LocalLow",
    "AppData/Local",
];
/// Folders that are caches or Windows' own, never saves.
const SKIP: [&str; 10] = [
    "temp",
    "microsoft",
    "d3dscache",
    "nvidia",
    "cache",
    "caches",
    "shadercache",
    "crashdumps",
    "inetcache",
    "gpucache",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Backup {
    /// File name of the zip ("2026-12-06T10-12-00.zip").
    pub file: String,
    /// Why it was made ("Before switching to GE-Proton11-16", "Backed up by hand").
    pub reason: String,
    /// RFC 3339.
    pub created: String,
    pub files: usize,
    pub bytes: u64,
}

fn dir(paths: &Paths, app_id: &str) -> PathBuf {
    paths.data.join("save-backups").join(app_id)
}

/// The prefix's drive_c: Steam's compatdata keeps it under pfx/, Heroic and Lutris at the top.
fn drive_c(prefix: &Path) -> Option<PathBuf> {
    [prefix.join("pfx/drive_c"), prefix.join("drive_c")]
        .into_iter()
        .find(|p| p.is_dir())
}

/// (path inside the zip, folder on disk) for every save folder in the prefix.
fn save_roots(prefix: &Path) -> Vec<(String, PathBuf)> {
    let Some(c) = drive_c(prefix) else {
        return vec![];
    };
    let mut out = Vec::new();
    for user in fs::read_dir(c.join("users"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = user.file_name().to_string_lossy().into_owned();
        if name.eq_ignore_ascii_case("public") || !user.path().is_dir() {
            continue;
        }
        for sub in SAVE_DIRS {
            let p = user.path().join(sub);
            if p.is_dir() && !p.is_symlink() {
                out.push((format!("users/{name}/{sub}"), p));
            }
        }
    }
    out
}

fn walk(root: &Path, rel: &str, out: &mut Vec<(String, PathBuf, u64)>) {
    for e in fs::read_dir(root).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(kind) = e.file_type() else { continue };
        // Windows' own folders inside Documents are links to elsewhere; links aren't followed.
        if kind.is_symlink() {
            continue;
        }
        let r = format!("{rel}/{name}");
        if kind.is_dir() {
            if SKIP.contains(&name.to_ascii_lowercase().as_str()) {
                continue;
            }
            walk(&e.path(), &r, out);
        } else if kind.is_file() {
            let size = e.metadata().map(|m| m.len()).unwrap_or(0);
            if size <= MAX_FILE {
                out.push((r, e.path(), size));
            }
        }
    }
}

/// Every save file in the prefix: (path inside the zip, file, size).
pub fn save_files(prefix: &Path) -> Vec<(String, PathBuf, u64)> {
    let mut out = Vec::new();
    for (rel, root) in save_roots(prefix) {
        walk(&root, &rel, &mut out);
    }
    out
}

/// Back up the game's saves. None when there's nothing to back up.
pub fn backup(paths: &Paths, app_id: &str, prefix: &Path, reason: &str) -> Result<Option<Backup>> {
    let files = save_files(prefix);
    if files.is_empty() {
        return Ok(None);
    }
    let bytes: u64 = files.iter().map(|f| f.2).sum();
    if bytes > MAX_TOTAL {
        bail!(
            "The game's Windows user folders hold {}, too much to be only saves, so no backup was made.",
            crate::oldlogs::size_text(bytes)
        );
    }
    let d = dir(paths, app_id);
    fs::create_dir_all(&d)?;
    // Two in the same second (a restore backs up first) get their own names.
    let stamp = crate::clock::stamp();
    let mut file = format!("{stamp}.zip");
    let mut n = 2;
    while d.join(&file).exists() {
        file = format!("{stamp}-{n}.zip");
        n += 1;
    }
    let tmp = d.join(format!("{file}.part"));
    let info = Backup {
        file: file.clone(),
        reason: reason.to_string(),
        created: crate::clock::now_rfc3339(),
        files: files.len(),
        bytes,
    };
    {
        let mut z = zip::ZipWriter::new(fs::File::create(&tmp)?);
        // Stored, not compressed: quick, so a Proton switch never waits long on it.
        let o = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored)
            .large_file(bytes > u32::MAX as u64);
        z.start_file("cachyplay-backup.json", o)?;
        z.write_all(serde_json::to_string_pretty(&info)?.as_bytes())?;
        for (rel, path, _) in &files {
            let Ok(mut f) = fs::File::open(path) else {
                continue;
            };
            z.start_file(rel.as_str(), o)?;
            std::io::copy(&mut f, &mut z)?;
        }
        z.finish()?;
    }
    fs::rename(&tmp, d.join(&file))?;
    // Keep the newest few.
    let all = list(paths, app_id);
    for old in all.iter().skip(KEEP) {
        let _ = fs::remove_file(d.join(&old.file));
    }
    Ok(Some(info))
}

/// This game's backups, newest first.
pub fn list(paths: &Paths, app_id: &str) -> Vec<Backup> {
    let mut v: Vec<Backup> = fs::read_dir(dir(paths, app_id))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".zip"))
        .filter_map(|e| {
            let mut z = zip::ZipArchive::new(fs::File::open(e.path()).ok()?).ok()?;
            let mut text = String::new();
            z.by_name("cachyplay-backup.json")
                .ok()?
                .read_to_string(&mut text)
                .ok()?;
            serde_json::from_str(&text).ok()
        })
        .collect();
    v.sort_by(|a, b| b.file.cmp(&a.file));
    v
}

/// Put a backup's files back into the prefix, after backing up what's there now.
pub fn restore(paths: &Paths, app_id: &str, prefix: &Path, file: &str) -> Result<usize> {
    if file.contains('/') || !file.ends_with(".zip") {
        bail!("That isn't one of this game's save backups.");
    }
    let src = dir(paths, app_id).join(file);
    let mut z = zip::ZipArchive::new(fs::File::open(&src).context("That backup is gone.")?)?;
    let c = drive_c(prefix)
        .context("The game has no Windows files to put the saves into yet. Start it once first.")?;
    // The Windows user can be named differently in a fresh prefix ("steamuser" in Steam's).
    let users: Vec<String> = fs::read_dir(c.join("users"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.eq_ignore_ascii_case("public"))
        .collect();
    let _ = backup(paths, app_id, prefix, "Before restoring a backup");
    let mut n = 0;
    for i in 0..z.len() {
        let mut f = z.by_index(i)?;
        let name = f.name()?.to_string();
        if name == "cachyplay-backup.json" || name.ends_with('/') {
            continue;
        }
        let parts: Vec<&str> = name.split('/').collect();
        if parts.len() < 3
            || parts[0] != "users"
            || parts.iter().any(|p| p.is_empty() || *p == "..")
        {
            bail!("The backup holds an unexpected file ({name}). Nothing more was restored.");
        }
        let user = if users.iter().any(|u| u == parts[1]) || users.len() != 1 {
            parts[1].to_string()
        } else {
            users[0].clone()
        };
        let to = c.join("users").join(user).join(parts[2..].join("/"));
        if let Some(p) = to.parent() {
            fs::create_dir_all(p)?;
        }
        let mut out = fs::File::create(&to)?;
        std::io::copy(&mut f, &mut out)?;
        n += 1;
    }
    Ok(n)
}

/// The game's prefix, for backups: Steam's compatdata or Heroic's and Lutris's Wine prefix.
pub fn prefix_of(ctx: &crate::manage::Ctx, game: &crate::steam::Game) -> Option<PathBuf> {
    ctx.steam.compatdata(game)
}

/// For the game page.
#[derive(Debug, Clone, Serialize)]
pub struct SavesInfo {
    /// The game has Windows files with save folders in them.
    pub found: bool,
    pub backups: Vec<Backup>,
}

pub fn info(ctx: &crate::manage::Ctx, game: &crate::steam::Game) -> SavesInfo {
    SavesInfo {
        found: prefix_of(ctx, game).is_some_and(|p| !save_roots(&p).is_empty()),
        backups: list(&ctx.paths, &game.app_id),
    }
}

/// Back up before a change, without letting a failed backup stop the change: the reason is
/// logged instead.
pub fn before_change(ctx: &crate::manage::Ctx, game: &crate::steam::Game, reason: &str) {
    if let Some(p) = prefix_of(ctx, game) {
        if let Err(e) = backup(&ctx.paths, &game.app_id, &p, reason) {
            crate::wrapper::log(
                &ctx.paths,
                &format!("save backup for {}: {e:#}", game.app_id),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    #[test]
    fn backs_up_saves_skips_caches_and_restores_into_a_fresh_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(&dir.path().join("home"));
        let prefix = dir.path().join("compatdata/1240440");
        let user = prefix.join("pfx/drive_c/users/steamuser");
        w(&user.join("Saved Games/Halo/slot1.sav"), "progress");
        w(
            &user.join("AppData/LocalLow/Studio/Game/settings.cfg"),
            "fov=90",
        );
        w(&user.join("AppData/Local/D3DSCache/big.bin"), "cache");
        w(&user.join("AppData/Local/Temp/x.tmp"), "tmp");
        w(&prefix.join("pfx/drive_c/users/Public/Documents/x"), "no");

        let b = backup(&p, "1240440", &prefix, "Before switching to GE-Proton11-16")
            .unwrap()
            .expect("made");
        assert_eq!(b.files, 2, "saves only: {b:?}");
        assert_eq!(
            list(&p, "1240440")[0].reason,
            "Before switching to GE-Proton11-16"
        );

        // Windows files reset: a fresh prefix, no saves.
        fs::remove_dir_all(&prefix).unwrap();
        fs::create_dir_all(prefix.join("pfx/drive_c/users/steamuser")).unwrap();
        assert_eq!(restore(&p, "1240440", &prefix, &b.file).unwrap(), 2);
        assert_eq!(
            fs::read_to_string(user.join("Saved Games/Halo/slot1.sav")).unwrap(),
            "progress"
        );
        assert_eq!(
            fs::read_to_string(user.join("AppData/LocalLow/Studio/Game/settings.cfg")).unwrap(),
            "fov=90"
        );
        // Restoring backed up the fresh prefix first (nothing in it to back up here), and the
        // original backup is still there.
        assert!(list(&p, "1240440").iter().any(|x| x.file == b.file));
        // More than a handful: the oldest go.
        for _ in 0..7 {
            backup(&p, "1240440", &prefix, "again").unwrap();
        }
        assert_eq!(list(&p, "1240440").len(), KEEP);
    }

    #[test]
    fn a_wine_prefix_with_another_user_name_and_the_newest_few_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(&dir.path().join("home"));
        let prefix = dir.path().join("Prefixes/Hades");
        w(
            &prefix.join("drive_c/users/matt/Documents/Saved Games/Hades/Profile1.sav"),
            "1",
        );
        let b = backup(&p, "heroic-Sugar", &prefix, "Backed up by hand")
            .unwrap()
            .unwrap();
        // Restored into a prefix whose only user has another name.
        let fresh = dir.path().join("Prefixes/Hades2");
        fs::create_dir_all(fresh.join("drive_c/users/steamuser")).unwrap();
        restore(&p, "heroic-Sugar", &fresh, &b.file).unwrap();
        assert!(fresh
            .join("drive_c/users/steamuser/Documents/Saved Games/Hades/Profile1.sav")
            .is_file());
        // Nothing to back up: no backup.
        assert!(backup(&p, "x", &dir.path().join("none"), "r")
            .unwrap()
            .is_none());
        // Refuses names that aren't its own backups.
        assert!(restore(&p, "heroic-Sugar", &prefix, "../../etc.zip").is_err());
    }
}
