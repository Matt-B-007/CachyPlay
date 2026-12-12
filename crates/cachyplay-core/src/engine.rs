// SPDX-License-Identifier: GPL-3.0-or-later
//! Which game engine a game uses, and which spellings of a graphics option that engine reads.
//!
//! Unity reads `-force-d3d12` and ignores `-dx12`; Unreal reads `-dx12` and `-d3d12` and ignores
//! `-force-d3d12`. Treating every spelling as the same would credit a fix that never took effect,
//! or skip adding one that would have. For an engine whose spellings aren't known (and when the
//! engine isn't known at all), every spelling counts.

use serde::Serialize;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    Unity,
    Unreal,
    Godot,
    Source,
    Source2,
    /// Halo's engine, in Halo: The Master Chief Collection. Its folders follow Unreal's naming
    /// (`MCC-Win64-Shipping.exe`), but the games themselves don't run on Unreal.
    Blam,
    /// Halo Infinite's engine.
    Slipspace,
    IdTech,
    ReEngine,
    RedEngine,
    Frostbite,
    CryEngine,
    Creation,
    GameMaker,
    RenPy,
    RpgMaker,
    Fna,
    #[default]
    Unknown,
}

/// Spellings of the same graphics mode. Any other option is only ever the same as itself.
/// Godot's options are two words (`--rendering-driver vulkan`); [`join_words`] keeps them together.
const SAME: &[&[&str]] = &[
    &[
        "-force-d3d12",
        "-dx12",
        "-d3d12",
        "-force-dx12",
        "--rendering-driver d3d12",
    ],
    &["-force-d3d11", "-dx11", "-d3d11", "-force-dx11"],
    &[
        "-force-vulkan",
        "-vulkan",
        "-vk",
        "--rendering-driver vulkan",
    ],
    &[
        "-force-glcore",
        "-gl",
        "-opengl",
        "--rendering-driver opengl3",
        "--video-driver gles3",
    ],
];

/// Options whose value is the next word.
const TWO_WORDS: &[&str] = &[
    "--rendering-driver",
    "--video-driver",
    "--rendering-method",
    "--display-driver",
];

impl Engine {
    /// The spellings this engine reads, when known. `None`: read them all as the same thing.
    fn spellings(self) -> Option<&'static [&'static str]> {
        match self {
            Engine::Unity => Some(&[
                "-force-d3d12",
                "-force-d3d11",
                "-force-vulkan",
                "-force-glcore",
            ]),
            Engine::Unreal => Some(&["-dx12", "-d3d12", "-dx11", "-d3d11", "-vulkan"]),
            Engine::Godot => Some(&[
                "--rendering-driver d3d12",
                "--rendering-driver vulkan",
                "--rendering-driver opengl3",
                "--video-driver gles3",
            ]),
            Engine::Source2 => Some(&["-vulkan", "-dx11", "-gl"]),
            _ => None,
        }
    }

    /// The name people know it by.
    pub fn name(self) -> &'static str {
        match self {
            Engine::Unity => "Unity",
            Engine::Unreal => "Unreal Engine",
            Engine::Godot => "Godot",
            Engine::Source => "Source",
            Engine::Source2 => "Source 2",
            Engine::Blam => "Blam!",
            Engine::Slipspace => "Slipspace",
            Engine::IdTech => "id Tech",
            Engine::ReEngine => "RE Engine",
            Engine::RedEngine => "REDengine",
            Engine::Frostbite => "Frostbite",
            Engine::CryEngine => "CryEngine",
            Engine::Creation => "Creation / Gamebryo",
            Engine::GameMaker => "GameMaker",
            Engine::RenPy => "Ren'Py",
            Engine::RpgMaker => "RPG Maker",
            Engine::Fna => "FNA / MonoGame",
            Engine::Unknown => "",
        }
    }

    /// One or two sentences for the engine tag: what it is, and which graphics options count.
    pub fn about(self) -> String {
        let what = match self {
            Engine::Blam => "Halo's own engine. The Master Chief Collection runs each Halo game on its own version of it. Its folders are named like Unreal's, but Unreal's options don't apply.",
            Engine::Slipspace => "Halo Infinite's own engine.",
            Engine::Source => "Valve's older engine.",
            Engine::Creation => "Bethesda's engine.",
            Engine::Fna => "A remake of Microsoft's XNA, used by many smaller games.",
            _ => "",
        };
        let reads = match self.spellings() {
            Some(s) => format!("Graphics options it reads: {}.", s.join(", ")),
            None => "Which graphics options it reads isn't known, so CachyPlay counts every spelling as the same."
                .to_string(),
        };
        if what.is_empty() {
            reads
        } else {
            format!("{what} {reads}")
        }
    }
}

fn group(opt: &str) -> Option<usize> {
    SAME.iter().position(|g| g.contains(&opt))
}

/// Which graphics mode an option asks for (Direct3D 12, Direct3D 11, Vulkan, OpenGL), as a
/// number; `None` for any other option. A game runs in one mode, so two fixes asking for
/// different ones can't both be in place.
pub fn graphics_mode(opt: &str) -> Option<usize> {
    group(&norm(opt))
}

fn norm(opt: &str) -> String {
    opt.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

/// Whether the engine acts on this option. Options that aren't graphics-mode spellings, and every
/// option for an engine whose spellings aren't known, count as read.
pub fn reads(engine: Engine, opt: &str) -> bool {
    let opt = norm(opt);
    if group(&opt).is_none() {
        return true;
    }
    engine.spellings().is_none_or(|s| s.contains(&opt.as_str()))
}

/// Two options mean the same thing to this engine: the same word, or two spellings of the same
/// graphics mode that the engine both reads.
pub fn same_option(engine: Engine, a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    a == b
        || (group(&a).is_some() && group(&a) == group(&b) && reads(engine, &a) && reads(engine, &b))
}

/// An option whose value is the next word.
pub fn takes_value(word: &str) -> bool {
    TWO_WORDS.contains(&word.to_ascii_lowercase().as_str())
}

/// Words as options: an option that takes a value (`--rendering-driver vulkan`) stays one option.
pub fn join_words<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut words = words.into_iter().peekable();
    while let Some(w) = words.next() {
        if takes_value(w) {
            if let Some(v) = words.next_if(|v| !v.starts_with('-')) {
                out.push(format!("{w} {v}"));
                continue;
            }
        }
        out.push(w.to_string());
    }
    out
}

/// [`join_words`] for a list that may hold either form.
pub fn joined(args: &[String]) -> Vec<String> {
    join_words(args.iter().flat_map(|a| a.split_whitespace()))
}

/// What was found in a game's folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub engine: Engine,
    /// The engine's version when the files say ("4.3" for Godot).
    pub version: Option<String>,
}

/// The engine of the game installed in `dir`, from the files engines leave behind. Looked up once
/// per folder.
pub fn detect(dir: &Path) -> Engine {
    found(dir).engine
}

/// [`detect`], with the version when the files give one.
pub fn found(dir: &Path) -> Found {
    found_at(dir, "")
}

/// [`detect`] for a game at a given Steam build: looked up again after the game updates.
pub fn detect_at(dir: &Path, build_id: &str) -> Engine {
    found_at(dir, build_id).engine
}

/// [`found`], remembered per folder and build.
pub fn found_at(dir: &Path, build_id: &str) -> Found {
    type Seen = HashMap<(PathBuf, String), Found>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let key = (dir.to_path_buf(), build_id.to_string());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    let seen = seen.get_or_insert_with(HashMap::new);
    if let Some(f) = seen.get(&key) {
        return f.clone();
    }
    let f = look(dir);
    seen.insert(key, f.clone());
    f
}

/// A folder's entries, names compared without case (Windows games aren't consistent about it).
struct Folder {
    lists: HashMap<PathBuf, Vec<(String, PathBuf, bool)>>,
}

impl Folder {
    fn list(&mut self, dir: &Path) -> &[(String, PathBuf, bool)] {
        self.lists.entry(dir.to_path_buf()).or_insert_with(|| {
            std::fs::read_dir(dir)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| {
                    let p = e.path();
                    let is_dir = p.is_dir();
                    (e.file_name().to_string_lossy().to_lowercase(), p, is_dir)
                })
                .collect()
        })
    }

    /// `rel` ("game/bin/win64/engine2.dll") under `dir`, whatever the case of each part.
    fn find(&mut self, dir: &Path, rel: &str) -> Option<PathBuf> {
        let mut at = dir.to_path_buf();
        for part in rel.split('/') {
            let part = part.to_lowercase();
            at = self
                .list(&at)
                .iter()
                .find(|(n, _, _)| *n == part)
                .map(|(_, p, _)| p.clone())?;
        }
        Some(at)
    }

    fn file(&mut self, dir: &Path, rel: &str) -> bool {
        self.find(dir, rel).is_some_and(|p| p.is_file())
    }

    fn dir(&mut self, dir: &Path, rel: &str) -> bool {
        self.find(dir, rel).is_some_and(|p| p.is_dir())
    }

    /// Entries of `rel` under `dir` (lower-case names), when it's a folder.
    fn entries(&mut self, dir: &Path, rel: &str) -> Vec<(String, PathBuf, bool)> {
        let Some(p) = (if rel.is_empty() {
            Some(dir.to_path_buf())
        } else {
            self.find(dir, rel)
        }) else {
            return vec![];
        };
        self.list(&p).to_vec()
    }

    fn any_ending(&mut self, dir: &Path, rel: &str, ends: &str) -> bool {
        self.entries(dir, rel)
            .iter()
            .any(|(n, _, d)| !d && n.ends_with(ends))
    }
}

const HALO_GAMES: &[&str] = &["halo1", "halo2", "halo3", "halo3odst", "haloreach", "halo4"];

/// The engine whose files are in `d` itself (not below it).
fn engine_in(f: &mut Folder, d: &Path) -> Option<Found> {
    let e = |engine| {
        Some(Found {
            engine,
            version: None,
        })
    };
    // Halo first: MCC's folders are named like Unreal's.
    if f.file(d, "mcclauncher.exe")
        || (f.dir(d, "MCC/Binaries") && HALO_GAMES.iter().any(|g| f.dir(d, g)))
    {
        return e(Engine::Blam);
    }
    if f.file(d, "HaloInfinite.exe") {
        return e(Engine::Slipspace);
    }
    let top = f.entries(d, "");
    let unity = f.file(d, "UnityPlayer.dll")
        || f.file(d, "UnityPlayer.so")
        || top.iter().any(|(n, p, is_dir)| {
            *is_dir
                && n.ends_with("_data")
                && (p.join("globalgamemanagers").is_file() || p.join("data.unity3d").is_file())
        });
    if unity {
        return e(Engine::Unity);
    }
    let shipping = |f: &mut Folder, p: &Path| {
        ["Binaries/Win64", "Binaries/Linux"].iter().any(|b| {
            f.entries(p, b)
                .iter()
                .any(|(n, _, d)| !d && n.contains("-shipping"))
        })
    };
    if f.dir(d, "Engine/Binaries")
        || f.dir(d, "Engine/Content")
        || shipping(f, d)
        || top
            .iter()
            .filter(|(_, _, is_dir)| *is_dir)
            .any(|(_, p, _)| shipping(f, p))
    {
        return e(Engine::Unreal);
    }
    if f.file(d, "game/bin/win64/engine2.dll") || f.file(d, "game/bin/linuxsteamrt64/libengine2.so")
    {
        return e(Engine::Source2);
    }
    if [
        "bin/engine.dll",
        "bin/engine.so",
        "bin/x64/engine.dll",
        "bin/linux64/engine_client.so",
    ]
    .iter()
    .any(|r| f.file(d, r))
        || ["hl2.exe", "hl2_linux", "hl2.sh"]
            .iter()
            .any(|r| f.file(d, r))
    {
        return e(Engine::Source);
    }
    // Godot: a .pck next to the program, or packed onto the end of it.
    for (n, p, is_dir) in &top {
        if *is_dir {
            continue;
        }
        let version = if n.ends_with(".pck") {
            godot_pck(p, 0)
        } else if n.ends_with(".exe") || n.ends_with(".x86_64") || n.ends_with(".arm64") {
            godot_embedded(p)
        } else {
            None
        };
        if let Some(v) = version {
            return Some(Found {
                engine: Engine::Godot,
                version: v,
            });
        }
    }
    if f.any_ending(d, "base", ".resources") || f.any_ending(d, "base", ".pk4") {
        return e(Engine::IdTech);
    }
    if f.file(d, "re_chunk_000.pak") {
        return e(Engine::ReEngine);
    }
    if f.dir(d, "archive/pc/content") || (f.dir(d, "bin/x64") && f.dir(d, "content/content0")) {
        return e(Engine::RedEngine);
    }
    if f.file(d, "Data/initfs_Win32") {
        return e(Engine::Frostbite);
    }
    if f.file(d, "Bin64/CrySystem.dll") || f.file(d, "bin/win_x64/CrySystem.dll") {
        return e(Engine::CryEngine);
    }
    if f.any_ending(d, "Data", ".esm") {
        return e(Engine::Creation);
    }
    if f.file(d, "data.win") || f.file(d, "game.unx") || f.file(d, "assets/game.unx") {
        return e(Engine::GameMaker);
    }
    if f.dir(d, "renpy") && f.dir(d, "game") {
        return e(Engine::RenPy);
    }
    if [
        "www/js/rpg_core.js",
        "js/rpg_core.js",
        "js/rmmz_core.js",
        "Game.rgss3a",
        "Game.rgss2a",
        "Game.rgssad",
    ]
    .iter()
    .any(|r| f.file(d, r))
    {
        return e(Engine::RpgMaker);
    }
    if [
        "FNA.dll",
        "MonoGame.Framework.dll",
        "Microsoft.Xna.Framework.dll",
    ]
    .iter()
    .any(|r| f.file(d, r))
    {
        return e(Engine::Fna);
    }
    None
}

fn look(dir: &Path) -> Found {
    let mut f = Folder {
        lists: HashMap::new(),
    };
    if let Some(found) = engine_in(&mut f, dir) {
        return found;
    }
    // Some games keep the program one folder down.
    let subs: Vec<PathBuf> = f
        .entries(dir, "")
        .into_iter()
        .filter(|(_, _, d)| *d)
        .map(|(_, p, _)| p)
        .collect();
    for p in subs {
        if let Some(found) = engine_in(&mut f, &p) {
            return found;
        }
    }
    Found::default()
}

/// A Godot pack starts with "GDPC", a format number, then the engine's major, minor and patch.
/// `Some(None)`: a Godot pack whose version couldn't be read.
fn godot_pck(path: &Path, at: u64) -> Option<Option<String>> {
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut head = [0u8; 20];
    let n = file.read(&mut head).ok()?;
    if n < 4 || &head[..4] != b"GDPC" {
        return None;
    }
    if n < 20 {
        return Some(None);
    }
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]);
    let (major, minor) = (word(8), word(12));
    Some((1..=9).contains(&major).then(|| format!("{major}.{minor}")))
}

/// A program with its Godot pack on the end: the last 12 bytes are the pack's size and "GDPC".
fn godot_embedded(path: &Path) -> Option<Option<String>> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len < 32 {
        return None;
    }
    file.seek(SeekFrom::Start(len - 12)).ok()?;
    let mut tail = [0u8; 12];
    file.read_exact(&mut tail).ok()?;
    if &tail[8..] != b"GDPC" {
        return None;
    }
    let size = u64::from_le_bytes(tail[..8].try_into().ok()?);
    let start = len.checked_sub(12)?.checked_sub(size)?;
    Some(godot_pck(path, start).flatten())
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
    fn godot_and_source_2_read_their_own_spellings() {
        assert!(reads(Engine::Godot, "--rendering-driver vulkan"));
        assert!(reads(Engine::Godot, "--rendering-driver  Vulkan"));
        assert!(!reads(Engine::Godot, "-vulkan"));
        assert!(!same_option(
            Engine::Godot,
            "-vulkan",
            "--rendering-driver vulkan"
        ));
        assert!(same_option(
            Engine::Unknown,
            "-vulkan",
            "--rendering-driver vulkan"
        ));
        assert!(reads(Engine::Source2, "-vulkan") && !reads(Engine::Source2, "-dx12"));
    }

    #[test]
    fn engines_without_known_spellings_count_every_one() {
        for e in [
            Engine::Blam,
            Engine::Slipspace,
            Engine::Source,
            Engine::RedEngine,
        ] {
            assert!(reads(e, "-dx12") && reads(e, "-force-d3d12"));
            assert!(same_option(e, "-dx12", "-force-d3d12"));
            assert!(e.about().contains("every spelling"));
            assert!(!e.name().is_empty());
        }
    }

    #[test]
    fn options_with_a_value_stay_together() {
        assert_eq!(
            join_words("--rendering-driver vulkan -nosplash".split(' ')),
            vec!["--rendering-driver vulkan", "-nosplash"]
        );
        // No value: left alone.
        assert_eq!(
            join_words("--rendering-driver -dx12".split(' ')),
            vec!["--rendering-driver", "-dx12"]
        );
        assert_eq!(
            joined(&["--video-driver".into(), "GLES3".into()]),
            vec!["--video-driver GLES3"]
        );
    }

    fn touch(p: &Path) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, "").unwrap();
    }

    fn pck(major: u32, minor: u32) -> Vec<u8> {
        let mut b = b"GDPC".to_vec();
        for w in [2u32, major, minor, 1] {
            b.extend(w.to_le_bytes());
        }
        b.extend([0u8; 16]);
        b
    }

    #[test]
    fn engines_are_found_from_their_files() {
        let base = std::env::temp_dir().join(format!("cp-engine-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let unity = base.join("unity");
        touch(&unity.join("Game_Data/globalgamemanagers"));
        let unreal = base.join("unreal");
        std::fs::create_dir_all(unreal.join("Game/Engine/Binaries")).unwrap();
        let shipping = base.join("shipping");
        touch(&shipping.join("FSD/Binaries/Win64/FSD-Win64-Shipping.exe"));
        // MCC: named like Unreal, but Halo's engine.
        let mcc = base.join("mcc");
        touch(&mcc.join("MCC/Binaries/Win64/MCC-Win64-Shipping.exe"));
        std::fs::create_dir_all(mcc.join("haloreach")).unwrap();
        let infinite = base.join("infinite");
        touch(&infinite.join("HaloInfinite.exe"));
        std::fs::create_dir_all(infinite.join("deploy")).unwrap();
        let godot = base.join("godot");
        std::fs::create_dir_all(&godot).unwrap();
        std::fs::write(godot.join("Game.pck"), pck(4, 3)).unwrap();
        let embedded = base.join("embedded");
        std::fs::create_dir_all(&embedded).unwrap();
        let mut exe = vec![b'M', b'Z'];
        exe.extend([0u8; 64]);
        let start = exe.len();
        exe.extend(pck(3, 5));
        let size = (exe.len() - start) as u64;
        exe.extend(size.to_le_bytes());
        exe.extend(b"GDPC");
        std::fs::write(embedded.join("Game.exe"), exe).unwrap();
        // A sound bank is a .pck too, but not a Godot one.
        let wwise = base.join("wwise");
        std::fs::create_dir_all(&wwise).unwrap();
        std::fs::write(wwise.join("Sounds.pck"), b"AKPK0000").unwrap();
        let source2 = base.join("source2");
        touch(&source2.join("game/bin/win64/engine2.dll"));
        let source = base.join("source");
        touch(&source.join("hl2.exe"));
        let cyberpunk = base.join("cyberpunk");
        std::fs::create_dir_all(cyberpunk.join("archive/pc/content")).unwrap();
        let renpy = base.join("renpy");
        std::fs::create_dir_all(renpy.join("renpy")).unwrap();
        std::fs::create_dir_all(renpy.join("game")).unwrap();
        let fna = base.join("fna");
        touch(&fna.join("fna.DLL"));
        let other = base.join("other");
        std::fs::create_dir_all(&other).unwrap();

        assert_eq!(detect(&unity), Engine::Unity);
        assert_eq!(detect(&unreal), Engine::Unreal);
        assert_eq!(detect(&shipping), Engine::Unreal);
        assert_eq!(detect(&mcc), Engine::Blam);
        assert_eq!(detect(&infinite), Engine::Slipspace);
        assert_eq!(
            found(&godot),
            Found {
                engine: Engine::Godot,
                version: Some("4.3".into())
            }
        );
        assert_eq!(found(&embedded).version.as_deref(), Some("3.5"));
        assert_eq!(detect(&wwise), Engine::Unknown);
        assert_eq!(detect(&source2), Engine::Source2);
        assert_eq!(detect(&source), Engine::Source);
        assert_eq!(detect(&cyberpunk), Engine::RedEngine);
        assert_eq!(detect(&renpy), Engine::RenPy);
        assert_eq!(detect(&fna), Engine::Fna);
        assert_eq!(detect(&other), Engine::Unknown);
        let exe: OsString = unity.join("Game.exe").into_os_string();
        assert_eq!(
            from_launch(&["proton".into(), "run".into(), exe]),
            Engine::Unity
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
