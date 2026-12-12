// SPDX-License-Identifier: GPL-3.0-or-later
//! Downloading, verifying (minisign signature and SHA-256) and installing a release over a user install.

use super::*;

/// Download, verify and install `release` over a user (~/.local/bin) install.
pub fn install(paths: &Paths, release: &Release) -> Result<String> {
    if install_kind(paths) != InstallKind::User {
        bail!("Only copies installed in ~/.local/bin can update themselves.");
    }
    let asset = release
        .asset
        .as_deref()
        .context("This release has no Linux build attached yet. Try again in a few minutes.")?;
    let dir = paths.cache.join("update");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let asset_path = dir.join(asset);
    let sums_name = release
        .sums_url
        .as_deref()
        .and_then(|u| u.rsplit('/').next())
        .filter(|n| *n == "SHA256SUMS.txt")
        .unwrap_or("SHA256SUMS");
    let sums_path = dir.join(sums_name);
    if release.sig_url.is_none() {
        bail!("This release isn't signed yet, so it isn't available. Try again in a few minutes.");
    }

    let curl_ok = |url: &Option<String>, to: &Path| {
        url.as_deref().is_some_and(|u| {
            curl(
                &[
                    "-fsSL",
                    "-A",
                    "CachyPlay-updater",
                    "-o",
                    &to.to_string_lossy(),
                    u,
                ],
                DOWNLOAD_TIMEOUT,
            )
            .is_some_and(|(ok, _, _)| ok)
        })
    };
    let got = curl_ok(&release.asset_url, &asset_path)
        && curl_ok(&release.sums_url, &sums_path)
        && curl_ok(&release.sig_url, &sig_path(&sums_path));
    if !got {
        if !gh_ready() {
            bail!("Couldn't download the update from GitHub.");
        }
        let d = dir.to_string_lossy().into_owned();
        let r = sys::run(
            "gh",
            &[
                "release",
                "download",
                &release.tag,
                "-R",
                REPO,
                "-p",
                asset,
                "-p",
                &format!("{sums_name}*"),
                "-D",
                &d,
                "--clobber",
            ],
            DOWNLOAD_TIMEOUT,
        );
        if !r.as_ref().is_some_and(|(ok, _, _)| *ok) {
            bail!(
                "Couldn't download the update: {}",
                r.map(|x| x.2).unwrap_or_default().trim()
            );
        }
    }
    install_from_files(paths, &asset_path, &sums_path, &release.tag)
}

/// The public keys releases are signed with (packaging/minisign.pub): the primary key used by
/// GitHub Actions and an offline backup key. A signature from either is accepted.
pub(super) const SIGNING_KEYS: &str = include_str!("../../../../packaging/minisign.pub");

/// The key lines (base64) in a minisign public key file; comment lines are skipped.
pub fn key_lines(text: &str) -> Vec<&str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("untrusted comment:"))
        .collect()
}

/// The signature file next to a checksum file: `SHA256SUMS` → `SHA256SUMS.minisig`.
pub fn sig_path(sums: &Path) -> PathBuf {
    let mut s = sums.as_os_str().to_owned();
    s.push(".minisig");
    PathBuf::from(s)
}

/// Check the checksum file's minisign signature against every embedded key; one must match.
/// With no keys at all (only possible in tests) nothing is checked.
pub fn verify_signature(keys: &str, sums_text: &str, sig_path: &Path) -> Result<()> {
    let keys: Vec<minisign_verify::PublicKey> = key_lines(keys)
        .into_iter()
        .map(|k| {
            minisign_verify::PublicKey::from_base64(k)
                .map_err(|e| anyhow::anyhow!("CachyPlay's signing key is invalid: {e}"))
        })
        .collect::<Result<_>>()?;
    if keys.is_empty() {
        return Ok(());
    }
    let sig_text = fs::read_to_string(sig_path)
        .context("This update isn't signed, so CachyPlay won't install it.")?;
    let sig = minisign_verify::Signature::decode(&sig_text)
        .map_err(|e| anyhow::anyhow!("The update's signature is unreadable: {e}"))?;
    if keys
        .iter()
        .any(|pk| pk.verify(sums_text.as_bytes(), &sig, false).is_ok())
    {
        return Ok(());
    }
    bail!("The update's signature doesn't match. It may have been tampered with; nothing was installed.")
}

/// The signing keys built into this copy of CachyPlay.
pub fn embedded_keys() -> &'static str {
    SIGNING_KEYS
}

/// Verify and install from an already-downloaded release archive.
pub fn install_from_files(paths: &Paths, archive: &Path, sums: &Path, tag: &str) -> Result<String> {
    install_from_files_with(paths, archive, sums, tag, SIGNING_KEYS)
}

pub(super) fn install_from_files_with(
    paths: &Paths,
    archive: &Path,
    sums: &Path,
    tag: &str,
    keys: &str,
) -> Result<String> {
    let name = archive
        .file_name()
        .context("bad archive path")?
        .to_string_lossy()
        .into_owned();
    let sums_text = fs::read_to_string(sums).context("checksum file missing")?;
    verify_signature(keys, &sums_text, &sig_path(sums))?;
    let expected = sums_text
        .lines()
        .find_map(|l| {
            let mut it = l.split_whitespace();
            let (h, f) = (it.next()?, it.next()?);
            (f.trim_start_matches('*') == name).then(|| h.to_lowercase())
        })
        .context("The checksum file doesn't list this download. Not installing.")?;
    let actual = sys::run("sha256sum", &[&archive.to_string_lossy()], NET_TIMEOUT)
        .and_then(|(ok, out, _)| {
            ok.then(|| out.split_whitespace().next().unwrap_or("").to_lowercase())
        })
        .context("Couldn't compute the download's checksum")?;
    if actual != expected {
        bail!("The download is damaged or was changed (checksum mismatch). Nothing was installed.");
    }

    let unpack = archive.with_file_name("unpacked");
    let _ = fs::remove_dir_all(&unpack);
    fs::create_dir_all(&unpack)?;
    let ok = sys::run(
        "tar",
        &[
            "--zstd",
            "-xf",
            &archive.to_string_lossy(),
            "-C",
            &unpack.to_string_lossy(),
        ],
        DOWNLOAD_TIMEOUT,
    )
    .is_some_and(|(ok, _, _)| ok);
    if !ok {
        bail!("Couldn't unpack the update (is zstd installed?). Nothing was installed.");
    }
    let new_cli = find_file(&unpack, "cachyplay")
        .context("The update doesn't contain the cachyplay program.")?;
    let new_gui = find_file(&unpack, GUI_BIN);

    // The new program must run and report the version we expect.
    let want = Version::parse(tag).context("bad version tag")?;
    fs::set_permissions(&new_cli, fs::Permissions::from_mode(0o755))?;
    let reported = sys::run(&new_cli.to_string_lossy(), &["--version"], NET_TIMEOUT)
        .and_then(|(ok, out, _)| ok.then_some(out))
        .and_then(|out| out.split_whitespace().last().and_then(Version::parse));
    if reported.as_ref() != Some(&want) {
        bail!("The downloaded program didn't start correctly. Nothing was installed.");
    }
    // The new build checks itself (starts, finds its files, reads settings) before it replaces
    // this one. No network and no other programs, so it takes a few seconds at most.
    let mut to_test = vec![new_cli.clone()];
    if let Some(g) = &new_gui {
        fs::set_permissions(g, fs::Permissions::from_mode(0o755))?;
        to_test.push(g.clone());
    }
    for bin in to_test {
        let result = sys::run(
            &bin.to_string_lossy(),
            &["--self-test", "--quick"],
            NET_TIMEOUT,
        );
        let ok = result.as_ref().is_some_and(|(ok, _, _)| *ok);
        // From beta.39 the window is Qt/Kirigami: a PC without Qt's libraries can't start it.
        if !ok
            && result
                .as_ref()
                .is_some_and(|(_, _, err)| missing_libraries(err))
        {
            bail!(
                "The new version's window needs Qt and KDE's Kirigami, which aren't installed. Install them with: {WINDOW_PACKAGES}, then update again. You still have {}.",
                crate::VERSION
            );
        }
        if !ok {
            bail!(
                "The new version failed its own check, so it wasn't installed. You still have {}.",
                crate::VERSION
            );
        }
    }

    let bin = paths.user_bin();
    let gui = bin.with_file_name(GUI_BIN);
    swap(&new_cli, &bin)?;
    if let Some(g) = &new_gui {
        swap(g, &gui)?;
    }
    let mut manifest: Manifest = read_json(&paths.install_manifest()).unwrap_or_default();
    manifest.version = tag.trim_start_matches('v').to_string();
    let _ = write_json(&paths.install_manifest(), &manifest);
    let _ = fs::remove_dir_all(archive.parent().unwrap_or(&unpack));
    note_history(paths, &format!("updated {} → {tag}", crate::VERSION));
    Ok(format!("Updated to {tag}. Restart CachyPlay to use it."))
}

/// The packages the desktop app's window needs (Plasma has them).
pub const WINDOW_PACKAGES: &str =
    "sudo pacman -S --needed qt6-declarative kirigami qqc2-desktop-style qt6-svg";

/// A program that couldn't start because a shared library is missing.
pub(super) fn missing_libraries(stderr: &str) -> bool {
    stderr.contains("error while loading shared libraries")
}

/// Keep the current file as `<name>.prev`, then atomically replace it.
pub(super) fn swap(new: &Path, target: &Path) -> Result<()> {
    if target.is_file() {
        fs::copy(target, prev_path(target))?;
    }
    atomic_write(target, &fs::read(new)?)?;
    fs::set_permissions(target, fs::Permissions::from_mode(0o755))?;
    Ok(())
}
