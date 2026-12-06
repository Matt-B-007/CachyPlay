// SPDX-License-Identifier: GPL-3.0-or-later
//! Fix-file updates between app releases.
//!
//! A fix pack is `cachyplay-fixes.zip` attached to a GitHub release (its own `fixes-N` release, or
//! an app release): the fix files (`<AppID>.toml`) and a `VERSION` file holding the pack's number.
//! The release's SHA256SUMS lists the zip and is minisign-signed with the same keys as app
//! updates, so a pack is installed only if the signature and the checksum both match. It goes to
//! CachyPlay's data folder (`recipes/`), and is used only while its number is higher than the fix
//! files built into this copy of CachyPlay: an app update with newer fix files always wins.
//! Checked with the daily update check; Beta also takes packs marked as pre-releases.

use crate::paths::Paths;
use crate::update::{Channel, Release};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

pub const ASSET: &str = "cachyplay-fixes.zip";
const BUNDLED_VERSION: &str = include_str!("../../../recipes/VERSION");

/// The number of the fix files built into this copy of CachyPlay.
pub fn bundled_number() -> u32 {
    BUNDLED_VERSION.trim().parse().unwrap_or(0)
}

fn version_in(dir: &Path) -> Option<u32> {
    fs::read_to_string(dir.join("VERSION"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The number of the downloaded pack, if one is installed.
pub fn installed_number(paths: &Paths) -> Option<u32> {
    version_in(&paths.recipes())
}

/// Whether the downloaded fix files are used (newer than the built-in ones).
pub fn downloaded_in_use(data_recipes: &Path) -> bool {
    version_in(data_recipes).is_some_and(|n| n > bundled_number())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PackRecord {
    pub number: u32,
    pub tag: String,
    /// RFC 3339.
    pub installed_at: String,
    pub games: usize,
}

fn record_file(paths: &Paths) -> PathBuf {
    paths.state.join("fix-pack.json")
}

pub fn record(paths: &Paths) -> Option<PackRecord> {
    crate::manage::read_json(&record_file(paths))
}

/// For Settings › Updates: which fix files are in use.
#[derive(Debug, Clone, Serialize)]
pub struct FixFilesStatus {
    pub bundled: u32,
    pub downloaded: Option<PackRecord>,
    pub in_use: u32,
}

pub fn status(paths: &Paths) -> FixFilesStatus {
    let downloaded = record(paths).filter(|_| downloaded_in_use(&paths.recipes()));
    FixFilesStatus {
        bundled: bundled_number(),
        in_use: downloaded
            .as_ref()
            .map(|r| r.number)
            .unwrap_or_else(bundled_number),
        downloaded,
    }
}

/// The newest release on the channel with a signed fix pack attached.
pub fn pick(releases: &[Release], channel: Channel) -> Option<&Release> {
    releases
        .iter()
        .filter(|r| channel == Channel::Beta || !r.prerelease)
        .find(|r| r.fixes_url.is_some() && r.sig_url.is_some() && r.sums_url.is_some())
}

fn sha256(path: &Path) -> Result<String> {
    crate::sys::run(
        "sha256sum",
        &[&path.to_string_lossy()],
        std::time::Duration::from_secs(30),
    )
    .and_then(|(ok, out, _)| ok.then(|| out.split_whitespace().next().unwrap_or("").to_lowercase()))
    .context("Couldn't compute the fix pack's checksum")
}

/// Check, unpack and install a downloaded pack. `Ok(None)` when it isn't newer than what's here.
pub fn install_from_files(
    paths: &Paths,
    keys: &str,
    zip_path: &Path,
    sums_path: &Path,
    tag: &str,
) -> Result<Option<PackRecord>> {
    let sums_text = fs::read_to_string(sums_path).context("reading the checksum file")?;
    crate::update::verify_signature(keys, &sums_text, &crate::update::sig_path(sums_path))?;
    let expected = sums_text
        .lines()
        .find_map(|l| {
            let mut it = l.split_whitespace();
            let (h, f) = (it.next()?, it.next()?);
            (f.trim_start_matches('*') == ASSET).then(|| h.to_lowercase())
        })
        .context("The checksum file doesn't list the fix pack. Not installing it.")?;
    if sha256(zip_path)? != expected {
        bail!("The fix pack is damaged or was changed (checksum mismatch). Nothing was installed.");
    }

    // Unpack into a folder beside the live one, check every file, then swap.
    let live = paths.recipes();
    let parent = live.parent().context("no data folder")?.to_path_buf();
    fs::create_dir_all(&parent)?;
    let fresh = parent.join("recipes.new");
    let _ = fs::remove_dir_all(&fresh);
    fs::create_dir_all(&fresh)?;
    let mut zip = zip::ZipArchive::new(fs::File::open(zip_path)?)
        .context("The fix pack isn't a readable zip")?;
    let mut games = 0;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i)?;
        let name = f.name()?.to_string();
        // Only plain files at the top: "<AppID>.toml" and VERSION. Anything else is refused.
        let ok_name = name == "VERSION"
            || name.strip_suffix(".toml").is_some_and(|id| {
                !id.is_empty()
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            });
        if !ok_name {
            bail!("The fix pack holds an unexpected file ({name}). Nothing was installed.");
        }
        let mut text = String::new();
        f.read_to_string(&mut text)?;
        if name.ends_with(".toml") {
            crate::recipes::Recipe::parse(&text)
                .with_context(|| format!("fix file {name} in the pack"))?;
            games += 1;
        }
        fs::write(fresh.join(&name), text)?;
    }
    let number =
        version_in(&fresh).context("The fix pack has no VERSION. Nothing was installed.")?;
    let have = installed_number(paths).unwrap_or(0).max(bundled_number());
    if number <= have {
        let _ = fs::remove_dir_all(&fresh);
        return Ok(None);
    }
    let old = parent.join("recipes.old");
    let _ = fs::remove_dir_all(&old);
    if live.exists() {
        fs::rename(&live, &old)?;
    }
    if let Err(e) = fs::rename(&fresh, &live) {
        let _ = fs::rename(&old, &live);
        return Err(e.into());
    }
    let _ = fs::remove_dir_all(&old);
    let rec = PackRecord {
        number,
        tag: tag.to_string(),
        installed_at: crate::clock::now_rfc3339(),
        games,
    };
    fs::create_dir_all(&paths.state)?;
    crate::manage::write_json(&record_file(paths), &rec)?;
    Ok(Some(rec))
}

/// Download and install the newest fix pack on the channel if it's newer than what's here.
pub fn update(paths: &Paths, releases: &[Release], channel: Channel) -> Result<Option<PackRecord>> {
    let Some(r) = pick(releases, channel) else {
        return Ok(None);
    };
    let dir = paths.cache.join("fix-pack");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let zip = dir.join(ASSET);
    let sums = dir.join("SHA256SUMS");
    let get = |url: &Option<String>, to: &Path| {
        url.as_deref().is_some_and(|u| {
            crate::sys::run(
                "curl",
                &[
                    "-fsSL",
                    "--max-time",
                    "60",
                    "-A",
                    "CachyPlay-updater",
                    "-o",
                    &to.to_string_lossy(),
                    u,
                ],
                std::time::Duration::from_secs(70),
            )
            .is_some_and(|(ok, _, _)| ok)
        })
    };
    if !(get(&r.fixes_url, &zip)
        && get(&r.sums_url, &sums)
        && get(&r.sig_url, &crate::update::sig_path(&sums)))
    {
        bail!("Couldn't download the fix pack from GitHub.");
    }
    install_from_files(paths, crate::update::embedded_keys(), &zip, &sums, &r.tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pack(dir: &Path, number: u32, extra: Option<(&str, &str)>) -> (PathBuf, PathBuf) {
        let zip_path = dir.join(ASSET);
        let f = fs::File::create(&zip_path).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("VERSION", o).unwrap();
        std::io::Write::write_all(&mut z, format!("{number}\n").as_bytes()).unwrap();
        z.start_file("5335510.toml", o).unwrap();
        std::io::Write::write_all(
            &mut z,
            include_str!("../../../recipes/5335510.toml").as_bytes(),
        )
        .unwrap();
        if let Some((name, text)) = extra {
            z.start_file(name, o).unwrap();
            std::io::Write::write_all(&mut z, text.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        let sum = sha256(&zip_path).unwrap();
        let sums = dir.join("SHA256SUMS");
        fs::write(&sums, format!("{sum}  {ASSET}\n")).unwrap();
        (zip_path, sums)
    }

    #[test]
    fn a_newer_checked_pack_is_installed_and_used() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(&dir.path().join("home"));
        let (zip, sums) = make_pack(dir.path(), bundled_number() + 1, None);
        // No keys (tests only): the signature isn't checked, the checksum still is.
        let rec = install_from_files(&p, "", &zip, &sums, "fixes-9")
            .unwrap()
            .expect("installed");
        assert_eq!(rec.number, bundled_number() + 1);
        assert_eq!(rec.games, 1);
        assert!(p.recipes().join("5335510.toml").is_file());
        assert!(downloaded_in_use(&p.recipes()));
        assert_eq!(status(&p).in_use, bundled_number() + 1);
        // The same pack again: nothing to do.
        assert!(install_from_files(&p, "", &zip, &sums, "fixes-9")
            .unwrap()
            .is_none());
    }

    #[test]
    fn an_older_damaged_or_odd_pack_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(&dir.path().join("home"));
        // Not newer than the built-in fix files.
        let (zip, sums) = make_pack(dir.path(), bundled_number(), None);
        assert!(install_from_files(&p, "", &zip, &sums, "fixes-1")
            .unwrap()
            .is_none());
        assert!(!p.recipes().exists());
        // Changed after signing: the checksum doesn't match.
        let (zip, sums) = make_pack(dir.path(), bundled_number() + 1, None);
        fs::write(&sums, format!("{}  {ASSET}\n", "0".repeat(64))).unwrap();
        let e = install_from_files(&p, "", &zip, &sums, "x")
            .unwrap_err()
            .to_string();
        assert!(e.contains("checksum mismatch"), "{e}");
        // A file that isn't a fix file.
        let (zip, sums) = make_pack(
            dir.path(),
            bundled_number() + 1,
            Some(("../evil.sh", "rm -rf ~")),
        );
        let e = install_from_files(&p, "", &zip, &sums, "x")
            .unwrap_err()
            .to_string();
        assert!(e.contains("unexpected file"), "{e}");
        // A broken fix file.
        let (zip, sums) = make_pack(
            dir.path(),
            bundled_number() + 1,
            Some(("1.toml", "not = [valid")),
        );
        assert!(install_from_files(&p, "", &zip, &sums, "x").is_err());
        assert!(!p.recipes().exists(), "nothing installed after any refusal");
    }

    #[test]
    fn a_real_signature_is_required_when_there_are_keys() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(&dir.path().join("home"));
        let (zip, sums) = make_pack(dir.path(), bundled_number() + 1, None);
        let e = install_from_files(&p, crate::update::embedded_keys(), &zip, &sums, "x")
            .unwrap_err()
            .to_string();
        assert!(e.contains("isn't signed"), "{e}");
    }
}
