// SPDX-License-Identifier: GPL-3.0-or-later
//! Games that run their own Linux version (often inside Steam Linux Runtime 1.0, 2.0 or 3.0)
//! rather than the Windows version through Proton. Read from the game's files and Steam's setting
//! for it: a Proton folder for the game can be left over from an earlier Proton start, so it
//! doesn't say which one runs.

use std::fs;
use std::io::Read;
use std::path::Path;

/// How deep into the game's folder to look: Windows games keep their .exe at the top or in a
/// folder or two below (Binaries/Win64), Linux ones their program the same way.
const DEPTH: usize = 3;
/// Enough entries for any game's top folders, without reading a whole install.
const MAX_ENTRIES: usize = 4000;

#[derive(Default)]
struct Found {
    exe: bool,
    linux: bool,
    seen: usize,
}

fn is_elf(path: &Path) -> bool {
    let mut head = [0u8; 4];
    fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && head == *b"\x7fELF"
}

fn walk(dir: &Path, depth: usize, f: &mut Found) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        f.seen += 1;
        if f.seen > MAX_ENTRIES {
            return;
        }
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            if depth > 1 {
                walk(&path, depth - 1, f);
            }
            continue;
        }
        if name.ends_with(".exe") {
            f.exe = true;
        } else if name.ends_with(".x86_64")
            || name.ends_with(".x86")
            || name == "unityplayer.so"
            || name.ends_with(".sh") && is_elf(&path)
        {
            f.linux = true;
        } else if !name.contains('.') && is_elf(&path) {
            // A program with no extension, such as "Game" or "game.bin"-less launchers.
            f.linux = true;
        }
    }
}

/// Whether the installed game is its Linux version: a Linux program in its folder and no Windows
/// one.
pub fn linux_build(install_dir: &Path) -> bool {
    let mut f = Found::default();
    walk(install_dir, DEPTH, &mut f);
    f.linux && !f.exe
}

/// Steam's internal names for its Linux runtimes, as set in a game's Compatibility menu.
pub fn runtime_name(tool: &str) -> Option<&'static str> {
    match tool {
        "steamlinuxruntime" => Some("Steam Linux Runtime 1.0 (scout)"),
        "steamlinuxruntime_soldier" => Some("Steam Linux Runtime 2.0 (soldier)"),
        "steamlinuxruntime_sniper" => Some("Steam Linux Runtime 3.0 (sniper)"),
        "steamlinuxruntime_4" | "steamlinuxruntime_medic" => Some("Steam Linux Runtime 4.0"),
        _ => None,
    }
}

/// How a game runs, when it's its Linux version: "the game's Linux version, in Steam Linux Runtime
/// 1.0 (scout)" when Steam is set to a runtime for it, else "the game's Linux version". None when
/// it runs through Proton (forced in Steam, or a Windows version).
pub fn runs_natively(forced: Option<&str>, install_dir: &Path) -> Option<String> {
    match forced {
        Some(t) => runtime_name(t).map(|r| format!("the game's Linux version, in {r}")),
        None => linux_build(install_dir).then(|| "the game's Linux version".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn elf(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"\x7fELF\x02\x01\x01").unwrap();
    }

    #[test]
    fn tells_a_linux_build_from_a_windows_one() {
        let dir = tempfile::tempdir().unwrap();
        let linux = dir.path().join("Carrots");
        elf(&linux.join("Quadrillion Carrots.x86_64"));
        fs::write(linux.join("UnityPlayer.so"), "").unwrap();
        assert!(linux_build(&linux));
        assert_eq!(
            runs_natively(None, &linux).as_deref(),
            Some("the game's Linux version")
        );
        // Steam set to a runtime for it says which.
        assert_eq!(
            runs_natively(Some("steamlinuxruntime"), &linux).as_deref(),
            Some("the game's Linux version, in Steam Linux Runtime 1.0 (scout)")
        );
        // Forced to a Proton: not native, whatever the files.
        assert_eq!(runs_natively(Some("GE-Proton11-16"), &linux), None);

        let windows = dir.path().join("Halo");
        fs::create_dir_all(windows.join("Binaries/Win64")).unwrap();
        fs::write(windows.join("Binaries/Win64/HaloInfinite.exe"), "MZ").unwrap();
        assert!(!linux_build(&windows));
        // A Linux helper next to a Windows game doesn't make it a Linux version.
        elf(&windows.join("helper"));
        assert!(!linux_build(&windows));
        // Nothing installed: not a Linux version.
        assert!(!linux_build(&dir.path().join("missing")));
    }
}
