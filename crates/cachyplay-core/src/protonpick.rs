// SPDX-License-Identifier: GPL-3.0-or-later
//! Which Proton to start a game on, worked out before its first start, with the reasons.
//!
//! What it looks at, most reliable first:
//! 1. Fixes for this very game inside the Protons installed: GE-Proton and proton-cachyos carry
//!    umu-protonfixes, one file per game (`protonfixes/gamefixes-steam/<AppID>.py`).
//! 2. The game's own files: a Linux version (no Proton needed), anti-cheat, Direct3D 12, the EA app
//!    or Ubisoft Connect, old Windows Media video.
//! 3. This PC: similar games (same engine) that ran well, and on which Proton.
//! 4. ProtonDB's rating, when that's turned on (its reports by Proton version aren't available
//!    without downloading the whole database, so only the rating is used).
//!
//! It only suggests: nothing is switched until the person presses the button. When nothing points
//! anywhere, it says so plainly and names the usual first choice.

use crate::compat::{family, friendly, version_key, Tool};
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProtonPick {
    /// Steam's internal name ("GE-Proton11-17").
    pub tool: String,
    /// What Steam shows ("GE-Proton11-17").
    pub display: String,
    /// "likely", "possible" or "no evidence".
    pub sure: &'static str,
    /// Each reason in plain words.
    pub reasons: Vec<String>,
    /// The game has a Linux version: Proton isn't needed (`tool` is then the fallback).
    pub linux_version: bool,
    /// Its anti-cheat blocks Linux: no Proton will get it online.
    pub blocked: bool,
}

/// What's known about the game and this PC.
pub struct Inputs<'a> {
    pub app_id: &'a str,
    pub install_dir: &'a Path,
    /// Steam's build ID: the game's folder is looked through again only after it changes.
    pub build_id: &'a str,
    pub tools: &'a [Tool],
    /// Protons the game already crashed on (never suggested).
    pub avoid: &'a [String],
    /// Similar games on this PC that ran well: (name, minutes, tool).
    pub similar: Vec<(String, i64, String)>,
    /// ProtonDB's rating ("gold"), when turned on.
    pub protondb: Option<String>,
}

/// GE-Proton and proton-cachyos keep their per-game fixes here (umu-protonfixes).
pub fn has_game_fix(tool_dir: &Path, app_id: &str) -> bool {
    let file = format!("{app_id}.py");
    [
        "protonfixes/gamefixes-steam",
        "files/protonfixes/gamefixes-steam",
    ]
    .iter()
    .any(|d| tool_dir.join(d).join(&file).is_file())
}

/// Files in the game's folder, a few levels down (enough for launchers, codecs and DLLs).
fn names(dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth == 0 || out.len() > 20_000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        out.push(n);
        if is_dir {
            names(&e.path(), depth - 1, out);
        }
    }
}

/// Facts from the game's files that bear on the Proton.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GameFiles {
    pub direct3d12: bool,
    pub ea_app: bool,
    pub ubisoft: bool,
    pub old_video: bool,
}

pub fn game_files(install_dir: &Path) -> GameFiles {
    let mut n = Vec::new();
    names(install_dir, 4, &mut n);
    let any = |f: &dyn Fn(&str) -> bool| n.iter().any(|x| f(x));
    GameFiles {
        direct3d12: any(&|x| {
            x == "d3d12core.dll"
                || x == "d3d12"
                || x.ends_with("_dx12.exe")
                || x.ends_with("-dx12.exe")
        }),
        ea_app: any(&|x| {
            x.starts_with("link2ea")
                || x == "eaanticheat.installer.exe"
                || x == "__installer"
                || x.starts_with("eacore")
        }),
        ubisoft: any(&|x| {
            x.starts_with("uplay_r1") || x.starts_with("upc_r2") || x == "uplay_install.state"
        }),
        old_video: any(&|x| x.ends_with(".wmv") || x.ends_with(".wma") || x.ends_with(".asf")),
    }
}

/// [`game_files`], looked through once per folder and build: again only after the game updates.
/// Kept in memory, so reading a game's page writes nothing.
pub fn game_files_at(install_dir: &Path, build_id: &str) -> GameFiles {
    type Seen = HashMap<(PathBuf, String), GameFiles>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let key = (install_dir.to_path_buf(), build_id.to_string());
    if let Some(f) = SEEN
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return f.clone();
    }
    // Looked through without holding the lock: another game's page needn't wait.
    let f = game_files(install_dir);
    SEEN.lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(key, f.clone());
    f
}

/// The suggestion, or None when no Proton is installed. Worked out again only when something it
/// rests on changes: the game (its folder or build), the Protons installed, the ones it crashed
/// on, similar games or ProtonDB's rating.
pub fn suggest(i: &Inputs) -> Option<ProtonPick> {
    type Picks = HashMap<String, Option<ProtonPick>>;
    static PICKS: Mutex<Option<Picks>> = Mutex::new(None);
    // A Proton updated in place (a package update keeps the folder's name) counts as a change.
    let tools: Vec<String> = i
        .tools
        .iter()
        .map(|t| {
            let changed = fs::metadata(&t.path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos());
            format!("{}={}@{changed:?}", t.name, t.path.display())
        })
        .collect();
    let key = format!(
        "{}|{}|{}|{tools:?}|{:?}|{:?}|{:?}",
        i.app_id,
        i.install_dir.display(),
        i.build_id,
        i.avoid,
        i.similar,
        i.protondb
    );
    let picks = || PICKS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = picks().get_or_insert_with(HashMap::new).get(&key) {
        return p.clone();
    }
    // Worked out without holding the lock: another game's page needn't wait.
    let p = work_out(i);
    picks()
        .get_or_insert_with(HashMap::new)
        .insert(key, p.clone());
    p
}

fn work_out(i: &Inputs) -> Option<ProtonPick> {
    let same = |a: &str, b: &str| friendly(a).eq_ignore_ascii_case(&friendly(b));
    let usable: Vec<&Tool> = i
        .tools
        .iter()
        .filter(|t| t.name != crate::compattool::NAME)
        .filter(|t| {
            !i.avoid
                .iter()
                .any(|b| same(b, &t.name) || same(b, &t.folder))
        })
        .collect();
    let newest = |fam: &str| {
        usable
            .iter()
            .filter(|t| family(&t.name) == fam)
            .max_by(|a, b| version_key(&a.name).cmp(&version_key(&b.name)))
            .copied()
    };
    // Points per kind of Proton, with the reasons that gave them.
    let fams = ["cachyos", "ge-proton", "experimental"];
    let mut score = [0u32; 3];
    let mut why: [Vec<String>; 3] = Default::default();
    let mut general: Vec<String> = Vec::new();
    let idx = |f: &str| fams.iter().position(|x| *x == f);

    // 1. Fixes for this game inside an installed Proton.
    for f in ["cachyos", "ge-proton"] {
        if let Some(t) = newest(f).filter(|t| has_game_fix(&t.path, i.app_id)) {
            let k = idx(f).unwrap();
            score[k] += 3;
            why[k].push(format!(
                "{} has fixes written for this game (umu-protonfixes).",
                t.display
            ));
        }
    }
    // 2. The game's files.
    let linux_version = crate::native::linux_build(i.install_dir);
    if linux_version {
        general.push("The game has a Linux version, so it doesn't need Proton at all; the Proton below is only if you choose the Windows version.".into());
    }
    let ac = crate::insights::anti_cheat(i.app_id, i.install_dir);
    let blocked = ac.as_ref().is_some_and(|a| a.blocks_linux);
    if let Some(a) = &ac {
        general.push(if a.blocks_linux {
            format!("It uses {}, which blocks Linux players online; no Proton gets past that.", a.kind)
        } else {
            format!("It uses {}: every Proton suggested here supports it, if the developer turned it on for Linux.", a.kind)
        });
    }
    let files = game_files_at(i.install_dir, i.build_id);
    if files.ea_app || files.ubisoft {
        let which = if files.ea_app {
            "the EA app"
        } else {
            "Ubisoft Connect"
        };
        for f in ["cachyos", "ge-proton"] {
            let k = idx(f).unwrap();
            score[k] += 1;
            why[k].push(format!("It starts through {which}, which GE-Proton and proton-cachyos handle better than Valve's Proton."));
        }
    }
    if files.old_video {
        for f in ["cachyos", "ge-proton"] {
            let k = idx(f).unwrap();
            score[k] += 1;
            why[k].push("It has old Windows Media videos, which play in GE-Proton and proton-cachyos (they include the codecs).".into());
        }
    }
    if files.direct3d12 {
        general.push("It uses Direct3D 12, where a newer VKD3D-Proton matters most: the newest build of each kind is picked.".into());
    }
    // 3. This PC: similar games that ran well.
    for (name, minutes, tool) in &i.similar {
        if let Some(k) = idx(&family(tool)) {
            score[k] += 2;
            why[k].push(format!(
                "{name}, a game like it, ran {} without a crash on {} on this PC.",
                crate::progress::mins_text(minutes * 60),
                friendly(tool)
            ));
        }
    }
    // 4. ProtonDB, only as context.
    if let Some(r) = &i.protondb {
        general.push(format!(
            "ProtonDB rates it {r} (its reports by Proton version aren't used)."
        ));
    }

    // The best kind that's installed; ties go to proton-cachyos, then GE-Proton, then Experimental.
    let best = (0..3)
        .filter(|k| newest(fams[*k]).is_some())
        .max_by_key(|k| (score[*k], 2 - *k))
        .map(|k| (k, newest(fams[k]).unwrap()))
        .or_else(|| newest("valve").map(|t| (usize::MAX, t)))
        .or_else(|| usable.first().map(|t| (usize::MAX, *t)))?;
    let (k, tool) = best;
    let points = if k == usize::MAX { 0 } else { score[k] };
    let mut reasons = if k == usize::MAX {
        vec![]
    } else {
        why[k].clone()
    };
    let sure = match points {
        0 => {
            reasons.push(format!(
                "Nothing points to one Proton for this game yet, so this is the usual first choice: the newest {} you have.",
                friendly(&tool.name)
            ));
            "no evidence"
        }
        1 | 2 => "possible",
        _ => "likely",
    };
    if !i.avoid.is_empty() {
        reasons.push(format!(
            "Leaves out the Protons it already crashed on: {}.",
            i.avoid
                .iter()
                .map(|t| friendly(t))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    reasons.extend(general);
    Some(ProtonPick {
        tool: tool.name.clone(),
        display: tool.display.clone(),
        sure,
        reasons,
        linux_version,
        blocked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn tool(dir: &Path, name: &str) -> Tool {
        let path = dir.join(name);
        fs::create_dir_all(&path).unwrap();
        Tool {
            name: name.into(),
            folder: name.into(),
            display: name.into(),
            path,
        }
    }

    fn inputs<'a>(game: &'a Path, tools: &'a [Tool], avoid: &'a [String]) -> Inputs<'a> {
        Inputs {
            app_id: "4242",
            install_dir: game,
            build_id: "1",
            tools,
            avoid,
            similar: vec![],
            protondb: None,
        }
    }

    #[test]
    fn with_no_evidence_it_says_so_and_names_the_usual_first_choice() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("game");
        fs::create_dir_all(&game).unwrap();
        let tools = [
            tool(t.path(), "GE-Proton11-16"),
            tool(t.path(), "GE-Proton11-17"),
            tool(t.path(), "proton_experimental"),
        ];
        let p = suggest(&inputs(&game, &tools, &[])).unwrap();
        assert_eq!(p.tool, "GE-Proton11-17");
        assert_eq!(p.sure, "no evidence");
        assert!(p.reasons[0].contains("Nothing points"), "{:?}", p.reasons);
    }

    #[test]
    fn a_proton_updated_in_place_is_looked_at_again() {
        // A package update keeps the folder's name (CachyOS's proton-cachyos), so the suggestion
        // must notice the folder itself changed, not only its name.
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("game");
        fs::create_dir_all(&game).unwrap();
        let tools = [
            tool(t.path(), "proton-cachyos-slr"),
            tool(t.path(), "GE-Proton11-17"),
        ];
        let before = suggest(&inputs(&game, &tools, &[])).unwrap();
        assert!(!before
            .reasons
            .iter()
            .any(|r| r.contains("fixes written for this game")));
        // The update brings a fix written for this game.
        std::thread::sleep(std::time::Duration::from_millis(20));
        fs::create_dir_all(tools[0].path.join("protonfixes/gamefixes-steam")).unwrap();
        fs::write(
            tools[0].path.join("protonfixes/gamefixes-steam/4242.py"),
            "",
        )
        .unwrap();
        let after = suggest(&inputs(&game, &tools, &[])).unwrap();
        assert_eq!(after.tool, "proton-cachyos-slr");
        assert!(
            after.reasons[0].contains("fixes written for this game"),
            "{:?}",
            after.reasons
        );
    }

    #[test]
    fn a_fix_written_for_the_game_wins_and_crashed_protons_are_left_out() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("game");
        fs::create_dir_all(&game).unwrap();
        let tools = [
            tool(t.path(), "proton-cachyos-11.0-20261015-slr"),
            tool(t.path(), "GE-Proton11-17"),
            tool(t.path(), "GE-Proton11-16"),
        ];
        fs::create_dir_all(tools[1].path.join("protonfixes/gamefixes-steam")).unwrap();
        fs::write(
            tools[1].path.join("protonfixes/gamefixes-steam/4242.py"),
            "",
        )
        .unwrap();
        let p = suggest(&inputs(&game, &tools, &[])).unwrap();
        assert_eq!(p.tool, "GE-Proton11-17");
        assert_eq!(p.sure, "likely");
        assert!(p.reasons[0].contains("fixes written for this game"));
        // It crashed on 11-17: the fix there no longer counts, and 11-16 has none.
        let avoid = vec!["GE-Proton11-17".to_string()];
        let p = suggest(&inputs(&game, &tools, &avoid)).unwrap();
        assert_eq!(p.tool, "proton-cachyos-11.0-20261015-slr");
        assert!(p.reasons.iter().any(|r| r.contains("already crashed on")));
    }

    #[test]
    fn game_files_and_similar_games_count() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("game");
        fs::create_dir_all(game.join("Movies")).unwrap();
        fs::write(game.join("Movies/intro.wmv"), "").unwrap();
        fs::write(game.join("uplay_r1_loader64.dll"), "").unwrap();
        fs::create_dir_all(game.join("D3D12")).unwrap();
        let f = game_files(&game);
        assert!(
            f.old_video && f.ubisoft && f.direct3d12 && !f.ea_app,
            "{f:?}"
        );
        let tools = [
            tool(t.path(), "proton_experimental"),
            tool(t.path(), "GE-Proton11-17"),
        ];
        let mut i = inputs(&game, &tools, &[]);
        i.similar = vec![(
            "Another Unity game".into(),
            95,
            "proton_experimental".into(),
        )];
        let p = suggest(&i).unwrap();
        // Ubisoft and videos give GE 2 points; the similar game gives Experimental 2: a tie goes
        // to GE-Proton (proton-cachyos isn't installed).
        assert_eq!(p.tool, "GE-Proton11-17", "{p:?}");
        assert_eq!(p.sure, "possible");
        assert!(p.reasons.iter().any(|r| r.contains("Direct3D 12")));
    }

    #[test]
    fn the_folder_is_looked_through_again_only_after_the_game_updates() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("game");
        fs::create_dir_all(&game).unwrap();
        assert!(!game_files_at(&game, "100").direct3d12);
        // New files without an update (Steam always gives a new build ID): the scan is reused.
        fs::create_dir_all(game.join("D3D12")).unwrap();
        assert!(!game_files_at(&game, "100").direct3d12);
        // The game updated: looked through again.
        assert!(game_files_at(&game, "101").direct3d12);
    }

    #[test]
    fn the_pick_is_worked_out_again_when_the_protons_installed_change() {
        let t = tempfile::tempdir().unwrap();
        let game = t.path().join("game");
        fs::create_dir_all(&game).unwrap();
        let one = [tool(t.path(), "GE-Proton11-16")];
        assert_eq!(
            suggest(&inputs(&game, &one, &[])).unwrap().tool,
            "GE-Proton11-16"
        );
        let two = [
            tool(t.path(), "GE-Proton11-16"),
            tool(t.path(), "GE-Proton11-17"),
        ];
        assert_eq!(
            suggest(&inputs(&game, &two, &[])).unwrap().tool,
            "GE-Proton11-17"
        );
    }

    #[test]
    fn no_proton_installed_means_no_suggestion() {
        let game = PathBuf::from("/nowhere");
        assert!(suggest(&inputs(&game, &[], &[])).is_none());
    }
}
