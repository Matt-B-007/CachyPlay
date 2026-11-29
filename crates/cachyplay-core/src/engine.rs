// SPDX-License-Identifier: GPL-3.0-or-later
//! Which game engine a game uses, and which spellings of a graphics option that engine reads.
//!
//! Unity reads `-force-d3d12` and ignores `-dx12`; Unreal reads `-dx12` and `-d3d12` and ignores
//! `-force-d3d12`. Treating every spelling as the same would credit a fix that never took effect,
//! or skip adding one that would have. When the engine isn't known, every spelling counts.

use serde::Serialize;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Unity,
    Unreal,
    #[default]
    Unknown,
}

/// Spellings of the same graphics mode. Any other option is only ever the same as itself.
const SAME: &[&[&str]] = &[
    &["-force-d3d12", "-dx12", "-d3d12", "-force-dx12"],
    &["-force-d3d11", "-dx11", "-d3d11", "-force-dx11"],
    &["-force-vulkan", "-vulkan", "-vk"],
];
const UNITY_READS: &[&str] = &["-force-d3d12", "-force-d3d11", "-force-vulkan"];
const UNREAL_READS: &[&str] = &["-dx12", "-d3d12", "-dx11", "-d3d11", "-vulkan"];

fn group(opt: &str) -> Option<usize> {
    SAME.iter().position(|g| g.contains(&opt))
}

/// Whether the engine acts on this option. Options that aren't graphics-mode spellings, and every
/// option for an unknown engine, count as read.
pub fn reads(engine: Engine, opt: &str) -> bool {
    let opt = opt.to_ascii_lowercase();
    if group(&opt).is_none() {
        return true;
    }
    match engine {
        Engine::Unity => UNITY_READS.contains(&opt.as_str()),
        Engine::Unreal => UNREAL_READS.contains(&opt.as_str()),
        Engine::Unknown => true,
    }
}

/// Two options mean the same thing to this engine: the same word, or two spellings of the same
/// graphics mode that the engine both reads.
pub fn same_option(engine: Engine, a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    a == b
        || (group(&a).is_some() && group(&a) == group(&b) && reads(engine, &a) && reads(engine, &b))
}

/// The engine of the game installed in `dir`, from the files engines leave behind. Looked up once
/// per folder.
pub fn detect(dir: &Path) -> Engine {
    static SEEN: Mutex<Option<HashMap<PathBuf, Engine>>> = Mutex::new(None);
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    if let Some(e) = seen.get(dir) {
        return *e;
    }
    let e = look(dir);
    seen.insert(dir.to_path_buf(), e);
    e
}

fn look(dir: &Path) -> Engine {
    let unity_here = |d: &Path| {
        d.join("UnityPlayer.dll").is_file()
            || d.join("UnityPlayer.so").is_file()
            || std::fs::read_dir(d)
                .into_iter()
                .flatten()
                .flatten()
                .any(|e| {
                    let p = e.path();
                    p.is_dir()
                        && p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| n.ends_with("_Data"))
                        && (p.join("globalgamemanagers").is_file()
                            || p.join("data.unity3d").is_file())
                })
    };
    let unreal_here =
        |d: &Path| d.join("Engine/Binaries").is_dir() || d.join("Engine/Content").is_dir();
    if unity_here(dir) {
        return Engine::Unity;
    }
    if unreal_here(dir) {
        return Engine::Unreal;
    }
    // Some games keep the executable one folder down.
    for sub in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = sub.path();
        if p.is_dir() {
            if unity_here(&p) {
                return Engine::Unity;
            }
            if unreal_here(&p) {
                return Engine::Unreal;
            }
        }
    }
    Engine::Unknown
}

/// The engine of the game Steam is starting, from Steam's install path or the program's folder.
pub fn from_launch(command: &[OsString]) -> Engine {
    if let Some(dir) = std::env::var_os("STEAM_COMPAT_INSTALL_PATH") {
        let e = detect(Path::new(&dir));
        if e != Engine::Unknown {
            return e;
        }
    }
    for c in command {
        let p = Path::new(c);
        let is_program = p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("exe") || x.eq_ignore_ascii_case("x86_64"));
        if is_program {
            if let Some(dir) = p.parent() {
                let e = detect(dir);
                if e != Engine::Unknown {
                    return e;
                }
            }
        }
    }
    Engine::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_engine_reads_its_own_spelling() {
        assert!(same_option(Engine::Unity, "-force-d3d12", "-force-d3d12"));
        assert!(!same_option(Engine::Unity, "-dx12", "-force-d3d12"));
        assert!(same_option(Engine::Unreal, "-dx12", "-d3d12"));
        assert!(!same_option(Engine::Unreal, "-force-d3d12", "-dx12"));
        assert!(same_option(Engine::Unknown, "-dx12", "-force-d3d12"));
        assert!(!same_option(Engine::Unknown, "-dx12", "-force-vulkan"));
        assert!(same_option(Engine::Unity, "-nosplash", "-nosplash"));
        assert!(!reads(Engine::Unity, "-dx12") && reads(Engine::Unity, "-nosplash"));
    }

    #[test]
    fn engines_are_found_from_their_files() {
        let base = std::env::temp_dir().join(format!("cp-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let unity = base.join("unity");
        std::fs::create_dir_all(unity.join("Game_Data")).unwrap();
        std::fs::write(unity.join("Game_Data/globalgamemanagers"), "").unwrap();
        let unreal = base.join("unreal");
        std::fs::create_dir_all(unreal.join("Game/Engine/Binaries")).unwrap();
        let other = base.join("other");
        std::fs::create_dir_all(&other).unwrap();
        assert_eq!(detect(&unity), Engine::Unity);
        assert_eq!(detect(&unreal), Engine::Unreal);
        assert_eq!(detect(&other), Engine::Unknown);
        let exe: OsString = unity.join("Game.exe").into_os_string();
        assert_eq!(
            from_launch(&["proton".into(), "run".into(), exe]),
            Engine::Unity
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
