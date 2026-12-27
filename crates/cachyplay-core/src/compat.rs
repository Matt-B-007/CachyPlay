// SPDX-License-Identifier: GPL-3.0-or-later
//! Steam compatibility tools (Proton versions): which ones are installed, which one a game is forced
//! to use, and switching a game to another one, the same as Steam's Properties → Compatibility →
//! "Force the use of a specific Steam Play compatibility tool". Needs Steam closed, like every
//! change CachyPlay makes to Steam's files, and can be undone.

use crate::fsutil::{atomic_write, backup};
use crate::manage::{read_json, write_json, Ctx};
use crate::vdf::Doc;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
pub struct Tool {
    /// Steam's internal name, written to config.vdf ("proton_experimental", "GE-Proton11-12").
    pub name: String,
    /// The tool's folder name, as it appears in Steam's launch commands.
    pub folder: String,
    /// What Steam shows in its menu.
    pub display: String,
    /// Where it's installed (for running it as CachyPlay's compatibility tool).
    #[serde(skip)]
    pub path: PathBuf,
}

/// The numbers in a tool's name, for "newest first": "GE-Proton11-12" → [11, 12],
/// "proton-cachyos-10.0-20251101-slr" → [10, 0, 20251101]. Compared as lists, 11-12 beats 10-25
/// (which a plain alphabetical sort gets wrong).
pub fn version_key(name: &str) -> Vec<u64> {
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse().ok())
        .collect()
}

/// Which family a tool belongs to, for comparing versions within one ("ge-proton", "cachyos",
/// "experimental", or its name without numbers).
pub fn family(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    if n.contains("cachyos") {
        "cachyos".into()
    } else if n.contains("ge-proton") || n.contains("proton-ge") {
        "ge-proton".into()
    } else if n.contains("experimental") {
        "experimental".into()
    } else if valve_number(name).is_some() {
        "valve".into()
    } else {
        n.chars().filter(|c| !c.is_ascii_digit()).collect()
    }
}

/// Valve's own numbered Protons, by Steam's internal name ("proton_10", "proton_63"), their folder
/// ("Proton 10.0", "Proton 9.0 (Beta)") or what Steam shows ("Proton 10.0-4"): (10, 0).
pub fn valve_number(name: &str) -> Option<(u64, u64)> {
    let n = name.to_ascii_lowercase();
    if let Some(d) = n.strip_prefix("proton_") {
        if d.is_empty() || !d.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let v: u64 = d.parse().ok()?;
        // Before 7.0 the minor number is part of the name: proton_63 is 6.3, proton_513 is 5.13.
        return if v >= 30 {
            Some((d[..1].parse().ok()?, d[1..].parse().ok()?))
        } else {
            Some((v, 0))
        };
    }
    let rest = n.strip_prefix("proton ")?;
    let mut parts = rest.split(|c: char| !c.is_ascii_digit());
    let major = parts.next()?.parse().ok()?;
    Some((
        major,
        parts.next().and_then(|m| m.parse().ok()).unwrap_or(0),
    ))
}

/// One name for a tool, however it's written: Steam's internal name, its folder or what Steam
/// shows. "Proton 10.0", "Proton 10.0-4" and "proton_10" are all "proton_10".
pub fn canonical(name: &str) -> String {
    if let Some((major, minor)) = valve_number(name) {
        return if minor == 0 {
            format!("proton_{major}")
        } else {
            format!("proton_{major}{minor}")
        };
    }
    let n = name.trim_end_matches("-x86_64").to_ascii_lowercase();
    match n.as_str() {
        "proton - experimental" | "proton experimental" => "proton_experimental".into(),
        "proton hotfix" => "proton_hotfix".into(),
        _ => n,
    }
}

/// Which generation of Valve's Proton a build name is made from: "GE-Proton11-12" → 11,
/// "proton-cachyos-10.0-20251101" → 10, "proton_9" → 9. None when the name doesn't say.
pub fn generation_of(name: &str) -> Option<u64> {
    if let Some((major, _)) = valve_number(name) {
        return Some(major);
    }
    version_key(name)
        .first()
        .copied()
        .filter(|g| (3..100).contains(g))
}

/// A tool's generation, by its name or, when that has no number (proton-cachyos-slr, Proton
/// Experimental), the build in its folder.
pub fn generation(t: &Tool) -> Option<u64> {
    generation_of(&t.name)
        .or_else(|| generation_of(&t.folder))
        .or_else(|| generation_of(&crate::protonbuilds::build_of(&t.path)?))
}

/// A tool's name for people, from its folder or Steam's internal name: "GE-Proton11-12-x86_64" →
/// "GE-Proton11-12", "proton_10" and "Proton 10.0" → "Proton 10.0", "proton_experimental" →
/// "Proton Experimental".
pub fn friendly(folder: &str) -> String {
    match canonical(folder).as_str() {
        "proton_experimental" => "Proton Experimental".into(),
        "proton_hotfix" => "Proton Hotfix".into(),
        _ => match valve_number(folder) {
            // "Proton 10.0-4" already says more.
            Some((a, b)) if !folder.contains('-') => format!("Proton {a}.{b}"),
            _ => folder.trim_end_matches("-x86_64").to_string(),
        },
    }
}

fn tool_from_vdf(dir: &Path) -> Option<Tool> {
    let text = fs::read_to_string(dir.join("compatibilitytool.vdf")).ok()?;
    let doc = Doc::parse(&text).ok()?;
    let tools = doc.lookup(&["compatibilitytools", "compat_tools"])?;
    let first = tools.children().first()?;
    let folder = dir.file_name()?.to_string_lossy().into_owned();
    let display = first
        .get("display_name")
        .and_then(|n| n.str())
        .map(friendly)
        .unwrap_or_else(|| friendly(&folder));
    Some(Tool {
        name: first.key.clone(),
        folder,
        display,
        path: dir.to_path_buf(),
    })
}

/// Where Arch packages (CachyOS's proton-cachyos) install compatibility tools for the whole PC.
pub const SYSTEM_TOOLS: &str = "/usr/share/steam/compatibilitytools.d";

/// [`SYSTEM_TOOLS`], or the folder the checks name instead (scripts/check.sh runs the tests once
/// with proton-cachyos there, as on most CachyOS PCs).
pub fn system_tools() -> PathBuf {
    std::env::var_os("CACHYPLAY_SYSTEM_TOOLS").map_or_else(|| SYSTEM_TOOLS.into(), PathBuf::from)
}

/// Valve's Protons in one Steam library: "Proton 10.0", "Proton 9.0 (Beta)", "Proton Hotfix" and
/// "Proton - Experimental", newest first.
fn valve_tools(library: &Path) -> Vec<Tool> {
    let common = library.join("steamapps/common");
    let Ok(rd) = fs::read_dir(&common) else {
        return vec![];
    };
    let mut out: Vec<Tool> = rd
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("Proton "))
        .filter(|e| e.path().join("proton").is_file())
        .filter_map(|e| {
            let folder = e.file_name().to_string_lossy().into_owned();
            let name = canonical(&folder);
            // Anything else named "Proton …" isn't one Steam has a name for.
            if !name.starts_with("proton_") {
                return None;
            }
            let path = e.path();
            let shown = friendly(&name);
            let display = match crate::protonbuilds::build_of(&path) {
                Some(b) if valve_number(&name).is_some() => {
                    crate::protonbuilds::with_build(&shown, &b)
                }
                _ => shown,
            };
            Some(Tool {
                name,
                folder,
                display,
                path,
            })
        })
        .collect();
    out.sort_by_key(|t| {
        std::cmp::Reverse((
            t.name == "proton_experimental",
            valve_number(&t.name).unwrap_or_default(),
        ))
    });
    out
}

/// Compatibility tools installed on this PC: Valve's Protons (from Steam: Experimental, 10.0,
/// 9.0, …) and everything in the compatibilitytools.d folders (GE-Proton, proton-cachyos, …).
pub fn installed(steam_root: &Path, libraries: &[PathBuf]) -> Vec<Tool> {
    let mut out: Vec<Tool> = Vec::new();
    for lib in libraries {
        for t in valve_tools(lib) {
            if !out.iter().any(|x| x.name == t.name) {
                out.push(t);
            }
        }
    }
    for dir in [steam_root.join("compatibilitytools.d"), system_tools()] {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for d in dirs {
            if let Some(t) = tool_from_vdf(&d) {
                // CachyPlay's own entry runs a Proton; it isn't one to suggest or switch to.
                if t.name != crate::compattool::NAME && !out.iter().any(|x| x.name == t.name) {
                    out.push(t);
                }
            }
        }
    }
    out
}

const MAPPING: [&str; 5] = [
    "InstallConfigStore",
    "Software",
    "Valve",
    "Steam",
    "CompatToolMapping",
];

fn config_path(ctx: &Ctx) -> PathBuf {
    ctx.steam.root.join("config/config.vdf")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct UndoRecord {
    /// What the game was forced to before CachyPlay changed it ("" or None: Steam's default).
    previous: Option<String>,
    /// What CachyPlay set.
    set: String,
    /// When (RFC 3339), so the status steps know which starts came after the switch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<String>,
}

fn undo_path(ctx: &Ctx, app_id: &str) -> PathBuf {
    ctx.paths
        .data
        .join("compat-tool")
        .join(format!("{app_id}.json"))
}

fn write_mapping(ctx: &Ctx, app_id: &str, name: &str) -> Result<()> {
    let path = config_path(ctx);
    let text = fs::read_to_string(&path)
        .with_context(|| format!("reading {} (has Steam run at least once?)", path.display()))?;
    fn field<'a>(app_id: &'a str, key: &'a str) -> Vec<&'a str> {
        let mut p: Vec<&str> = MAPPING.to_vec();
        p.push(app_id);
        p.push(key);
        p
    }
    let mut new = Doc::parse(&text)?.with_str(&field(app_id, "name"), name)?;
    new = Doc::parse(&new)?.with_str(&field(app_id, "config"), "")?;
    new = Doc::parse(&new)?.with_str(
        &field(app_id, "priority"),
        if name.is_empty() { "0" } else { "250" },
    )?;
    backup(&path, &ctx.paths.data.join("backups/steam-config"), 5)?;
    let mut allowed: Vec<String> = MAPPING.iter().map(|k| k.to_ascii_lowercase()).collect();
    allowed.push(app_id.to_string());
    crate::fsutil::verified_vdf_write(&path, &text, &new, &[allowed.join("/")])?;
    if ctx.steam.compat_tool(app_id).unwrap_or_default() != name {
        let _ = atomic_write(&path, text.as_bytes());
        bail!("verification failed after writing Steam's compatibility setting for {app_id}; the original was restored");
    }
    Ok(())
}

/// The game is set to CachyPlay in Steam's Compatibility menu: CachyPlay picks its Proton, and
/// switching needs no change to Steam's files (so Steam can stay open).
pub fn via_cachyplay(ctx: &Ctx, app_id: &str) -> bool {
    ctx.steam.compat_tool(app_id).as_deref() == Some(crate::compattool::NAME)
}

/// The Proton a game starts on, when CachyPlay can tell: the one CachyPlay picks for a game set to
/// it in Steam, or the one forced in Steam. None for Steam's default.
pub fn game_proton(ctx: &Ctx, app_id: &str) -> Option<Tool> {
    let tools = installed(&ctx.steam.root, &ctx.steam.library_folders());
    if via_cachyplay(ctx, app_id) {
        return crate::compattool::resolve(&ctx.paths, app_id, &tools);
    }
    let name = ctx.steam.compat_tool(app_id)?;
    tools
        .into_iter()
        .find(|t| t.name == name || t.folder == name)
}

/// Whether a Proton runs games inside the Steam Linux Runtime (its manifest asks for one), as
/// Easy Anti-Cheat and BattlEye need.
pub fn in_runtime(tool: &Tool) -> bool {
    crate::compattool::manifest(&tool.path).is_some_and(|m| m.runtime.is_some())
}

/// Force `app_id` to use `tool`. Remembers what it was before, for undo.
pub fn switch(ctx: &Ctx, app_id: &str, tool: &Tool) -> Result<()> {
    // A different Proton can upgrade the game's Windows files in ways the old one can't read
    // back: back up the saves first.
    if let Some(g) = ctx.steam.find_game(app_id) {
        crate::savebackup::before_change(ctx, &g, &format!("Before switching to {}", tool.display));
    }
    if via_cachyplay(ctx, app_id) {
        crate::compattool::choose(&ctx.paths, app_id, &tool.name)?;
        let _ = crate::tries::record_on(
            &ctx.paths,
            app_id,
            &format!("proton:{}", tool.name),
            &format!("Switch to {}", friendly(&tool.name)),
        );
        return Ok(());
    }
    // Heroic: its own setting for the game, saved whole for Undo; no Steam restart involved.
    let previous = if crate::launchers::is_other(app_id) {
        let o = crate::launchers::find(&ctx.steam.home, app_id)
            .context("That game isn't installed any more")?;
        Some(format!("json:{}", crate::launchers::set_tool(&o, tool)?))
    } else {
        ctx.require_editable()?;
        let previous = ctx.steam.compat_tool(app_id);
        write_mapping(ctx, app_id, &tool.name)?;
        previous
    };
    let p = undo_path(ctx, app_id);
    let mut rec: UndoRecord = read_json(&p).unwrap_or(UndoRecord {
        previous: previous.clone(),
        set: String::new(),
        at: None,
    });
    rec.set = tool.name.clone();
    rec.at = Some(crate::clock::now_rfc3339());
    write_json(&p, &rec)?;
    let _ = crate::tries::record_on(
        &ctx.paths,
        app_id,
        &format!("proton:{}", tool.name),
        &format!("Switch to {}", friendly(&tool.name)),
    );
    Ok(())
}

/// The tool CachyPlay switched this game to, if it did.
pub fn switched_to(ctx: &Ctx, app_id: &str) -> Option<String> {
    if via_cachyplay(ctx, app_id) {
        return crate::compattool::chosen(&ctx.paths, app_id).map(|(t, _)| t);
    }
    read_json::<UndoRecord>(&undo_path(ctx, app_id)).map(|r| r.set)
}

/// When CachyPlay switched the tool (wall-clock time), if it recorded it.
pub fn switched_at(ctx: &Ctx, app_id: &str) -> Option<crate::clock::DateTime> {
    if via_cachyplay(ctx, app_id) {
        return crate::clock::wall(&crate::compattool::chosen(&ctx.paths, app_id)?.1);
    }
    let r: UndoRecord = read_json(&undo_path(ctx, app_id))?;
    crate::clock::wall(r.at.as_deref()?)
}

/// Put the game back on the tool it used before CachyPlay changed it.
pub fn undo(ctx: &Ctx, app_id: &str) -> Result<()> {
    if via_cachyplay(ctx, app_id) {
        let had = crate::compattool::chosen(&ctx.paths, app_id)
            .context("CachyPlay hasn't chosen a Proton for this game")?;
        crate::compattool::clear(&ctx.paths, app_id)?;
        let _ = crate::tries::record_off(&ctx.paths, app_id, &format!("proton:{}", had.0), None);
        return Ok(());
    }
    let p = undo_path(ctx, app_id);
    let rec: UndoRecord =
        read_json(&p).context("CachyPlay hasn't changed this game's compatibility tool")?;
    if crate::launchers::is_other(app_id) {
        let o = crate::launchers::find(&ctx.steam.home, app_id)
            .context("That game isn't installed any more")?;
        let prev = rec
            .previous
            .as_deref()
            .and_then(|x| x.strip_prefix("json:"))
            .unwrap_or("null");
        crate::launchers::restore_tool(&o, prev)?;
    } else {
        ctx.require_editable()?;
        write_mapping(ctx, app_id, rec.previous.as_deref().unwrap_or(""))?;
    }
    fs::remove_file(&p)?;
    let _ = crate::tries::record_off(&ctx.paths, app_id, &format!("proton:{}", rec.set), None);
    Ok(())
}

/// Every game whose compatibility tool CachyPlay switched: (AppID, tool it switched to).
pub fn all_switched(ctx: &Ctx) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = fs::read_dir(ctx.paths.data.join("compat-tool"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.path().file_stem()?.to_string_lossy().into_owned();
            let rec: UndoRecord = read_json(&e.path())?;
            Some((id, rec.set))
        })
        .collect();
    v.sort();
    v
}

/// For restore-all and uninstall. Without `keep`, puts every switched game back on the tool it
/// used before. With `keep` (the player keeps working settings), leaves the switch in Steam and
/// forgets the undo record, so it becomes the player's own setting. Returns one line per game.
pub fn revert_all(ctx: &Ctx, keep: bool) -> Vec<String> {
    let mut lines = Vec::new();
    for (id, set) in all_switched(ctx) {
        let name = ctx
            .steam
            .find_game(&id)
            .map(|g| g.name)
            .unwrap_or_else(|| id.clone());
        if keep {
            let _ = fs::remove_file(undo_path(ctx, &id));
            lines.push(format!(
                "{name}: kept on {} (Properties → Compatibility in Steam)",
                friendly(&set)
            ));
            continue;
        }
        let before = read_json::<UndoRecord>(&undo_path(ctx, &id)).and_then(|r| r.previous);
        match undo(ctx, &id) {
            Ok(()) => lines.push(format!(
                "{name}: compatibility tool back to {}",
                before.as_deref().map(friendly).unwrap_or_else(|| "Steam's default".into())
            )),
            Err(e) => lines.push(format!("{name}: couldn't put the compatibility tool back ({e:#}); change it in Steam → Properties → Compatibility")),
        }
    }
    lines
}

/// Where earlier Windows-file resets left copies, for the uninstall message.
pub fn kept_copies_note(ctx: &Ctx) -> Option<String> {
    let kept = crate::prefix::all_kept(&ctx.steam.library_folders());
    if kept.is_empty() {
        return None;
    }
    let total: u64 = kept.iter().map(|k| k.2).sum();
    let dirs: Vec<String> = kept.iter().map(|k| k.0.display().to_string()).collect();
    Some(format!(
        "Old copies of games' Windows files from resets are still there ({}). Delete these folders if the games run fine: {}",
        crate::prefix::human_size(total),
        dirs.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FakeSteam;

    fn tool_dir(root: &Path, folder: &str, name: &str, display: &str) {
        let d = root.join("compatibilitytools.d").join(folder);
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("compatibilitytool.vdf"),
            format!("\"compatibilitytools\"\n{{\n\t\"compat_tools\"\n\t{{\n\t\t\"{name}\"\n\t\t{{\n\t\t\t\"install_path\" \".\"\n\t\t\t\"display_name\" \"{display}\"\n\t\t}}\n\t}}\n}}\n"),
        )
        .unwrap();
    }

    /// A game set to CachyPlay in Steam: switching Proton is CachyPlay's own choice, made at once
    /// even with Steam open, and Steam's settings aren't touched.
    #[test]
    fn switching_a_game_set_to_cachyplay_needs_no_steam_restart() {
        let f = FakeSteam::new();
        let root = f.steam_root();
        tool_dir(
            &root,
            "GE-Proton11-12-x86_64",
            "GE-Proton11-12",
            "GE-Proton11-12",
        );
        crate::compattool::install(&root, Path::new("/usr/bin/true")).unwrap();
        fs::create_dir_all(root.join("config")).unwrap();
        let config = "\"InstallConfigStore\"\n{\n \"Software\"\n {\n  \"Valve\"\n  {\n   \"Steam\"\n   {\n    \"CompatToolMapping\"\n    {\n     \"1240440\"\n     {\n      \"name\" \"cachyplay\"\n     }\n    }\n   }\n  }\n }\n}\n";
        fs::write(root.join("config/config.vdf"), config).unwrap();
        f.start_steam();
        let ctx = f.ctx();
        assert!(via_cachyplay(&ctx, "1240440"));
        let tools = installed(&root, std::slice::from_ref(&root));
        // CachyPlay's own entry isn't a Proton to offer.
        assert!(tools.iter().all(|t| t.name != crate::compattool::NAME));
        let ge = tools.iter().find(|t| t.name == "GE-Proton11-12").unwrap();
        switch(&ctx, "1240440", ge).unwrap();
        assert_eq!(
            switched_to(&ctx, "1240440").as_deref(),
            Some("GE-Proton11-12")
        );
        assert!(switched_at(&ctx, "1240440").is_some());
        assert_eq!(
            fs::read_to_string(root.join("config/config.vdf")).unwrap(),
            config
        );
        assert!(
            ctx.status(&ctx.steam.find_game("1240440").unwrap())
                .unwrap()
                .applied
        );
        undo(&ctx, "1240440").unwrap();
        assert_eq!(switched_to(&ctx, "1240440"), None);
    }

    #[test]
    fn valves_own_protons_are_found_with_their_exact_version() {
        let f = FakeSteam::new();
        let root = f.steam_root();
        for (folder, version) in [
            ("Proton 10.0", "1756993463 proton-10.0-4"),
            ("Proton 9.0 (Beta)", "1733265492 proton-9.0-4"),
            (
                "Proton - Experimental",
                "1761000000 experimental-11.0-20261120",
            ),
        ] {
            let d = root.join("steamapps/common").join(folder);
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("proton"), "").unwrap();
            fs::write(d.join("version"), version).unwrap();
        }
        // An empty leftover folder isn't an installed Proton.
        fs::create_dir_all(root.join("steamapps/common/Proton 8.0")).unwrap();
        let tools: Vec<Tool> = installed(&root, std::slice::from_ref(&root))
            .into_iter()
            .filter(|t| t.name.starts_with("proton_"))
            .collect();
        let got: Vec<(&str, &str, Option<u64>)> = tools
            .iter()
            .map(|t| (t.name.as_str(), t.display.as_str(), generation(t)))
            .collect();
        assert_eq!(
            got,
            [
                ("proton_experimental", "Proton Experimental", Some(11)),
                ("proton_10", "Proton 10.0-4", Some(10)),
                ("proton_9", "Proton 9.0-4", Some(9)),
            ]
        );
    }

    #[test]
    fn finds_tools_and_switches_with_undo() {
        let f = FakeSteam::new();
        let root = f.steam_root();
        tool_dir(
            &root,
            "GE-Proton11-12-x86_64",
            "GE-Proton11-12",
            "GE-Proton11-12",
        );
        fs::create_dir_all(root.join("steamapps/common/Proton - Experimental")).unwrap();
        fs::write(
            root.join("steamapps/common/Proton - Experimental/proton"),
            "",
        )
        .unwrap();
        let tools = installed(&root, std::slice::from_ref(&root));
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
        assert!(
            names.contains(&"proton_experimental") && names.contains(&"GE-Proton11-12"),
            "{names:?}"
        );
        let ge = tools.iter().find(|t| t.name == "GE-Proton11-12").unwrap();
        assert_eq!(ge.folder, "GE-Proton11-12-x86_64");

        let ctx = f.ctx();
        let before = ctx.steam.compat_tool("1240440");
        switch(&ctx, "1240440", ge).unwrap();
        assert_eq!(
            ctx.steam.compat_tool("1240440").as_deref(),
            Some("GE-Proton11-12")
        );
        assert_eq!(
            switched_to(&ctx, "1240440").as_deref(),
            Some("GE-Proton11-12")
        );
        undo(&ctx, "1240440").unwrap();
        assert_eq!(ctx.steam.compat_tool("1240440"), before);
        assert!(switched_to(&ctx, "1240440").is_none());

        // Restore-all puts it back...
        switch(&ctx, "1240440", ge).unwrap();
        assert_eq!(all_switched(&ctx).len(), 1);
        let lines = revert_all(&ctx, false);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].contains("back to"), "{lines:?}");
        assert_eq!(ctx.steam.compat_tool("1240440"), before);
        assert!(all_switched(&ctx).is_empty());
        // ...and "keep my settings" leaves it in Steam as the player's own setting.
        switch(&ctx, "1240440", ge).unwrap();
        let lines = revert_all(&ctx, true);
        assert!(lines[0].contains("kept on GE-Proton11-12"), "{lines:?}");
        assert_eq!(
            ctx.steam.compat_tool("1240440").as_deref(),
            Some("GE-Proton11-12")
        );
        assert!(all_switched(&ctx).is_empty());
    }

    #[test]
    fn mentions_kept_copies_on_uninstall() {
        let f = FakeSteam::new();
        let ctx = f.ctx();
        assert!(kept_copies_note(&ctx).is_none());
        let lib = ctx.steam.library_folders()[0].clone();
        let kept = lib.join("steamapps/compatdata/1240440.cachyplay-kept-2026-11-20_10-00-00");
        fs::create_dir_all(&kept).unwrap();
        fs::write(kept.join("user.reg"), "x").unwrap();
        let note = kept_copies_note(&ctx).unwrap();
        assert!(
            note.contains("1240440.cachyplay-kept-2026-11-20_10-00-00"),
            "{note}"
        );
    }

    #[test]
    fn friendly_names() {
        assert_eq!(friendly("GE-Proton11-12-x86_64"), "GE-Proton11-12");
        assert_eq!(friendly("Proton - Experimental"), "Proton Experimental");
    }
}

/// A game set to a Proton that isn't installed any more (ProtonUp-Qt removed it, or its package
/// was uninstalled), with the closest one that is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MissingTool {
    pub app_id: String,
    pub game: String,
    /// "GE-Proton11-11"
    pub tool: String,
    /// The newest installed one of the same family, or of any family.
    pub replacement: Option<Tool>,
}

/// Steam's own Protons ("proton_9", "proton_experimental") and runtimes are installed by Steam
/// when a game needs them, so only tools from compatibilitytools.d can go missing.
fn steam_managed(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("proton_") || n.starts_with("steamlinuxruntime") || n == "cachyplay"
}

/// The installed tool to use instead of `missing`: newest of its family, else the newest
/// proton-cachyos, GE-Proton or Experimental.
pub fn replacement_for(missing: &str, tools: &[Tool]) -> Option<Tool> {
    let newest = |want: &dyn Fn(&Tool) -> bool| {
        tools
            .iter()
            .filter(|t| want(t))
            .max_by(|a, b| version_key(&a.name).cmp(&version_key(&b.name)))
            .cloned()
    };
    let fam = family(missing);
    newest(&|t| family(&t.name) == fam)
        .or_else(|| newest(&|t| family(&t.name) == "cachyos"))
        .or_else(|| newest(&|t| family(&t.name) == "ge-proton"))
        .or_else(|| newest(&|t| family(&t.name) == "experimental"))
        .or_else(|| newest(&|t| family(&t.name) == "valve"))
}

/// Every installed game set to a Proton that's gone, from one read of Steam's settings.
pub fn missing_tools(ctx: &Ctx) -> Vec<MissingTool> {
    let tools = installed(&ctx.steam.root, &ctx.steam.library_folders());
    let Ok(text) = fs::read_to_string(config_path(ctx)) else {
        return vec![];
    };
    let Ok(doc) = Doc::parse(&text) else {
        return vec![];
    };
    let mut out = Vec::new();
    for g in ctx.steam.games() {
        let mut path: Vec<&str> = MAPPING.to_vec();
        path.push(&g.app_id);
        path.push("name");
        let Some(name) = doc.get_str(&path).filter(|n| !n.is_empty()) else {
            continue;
        };
        if steam_managed(name) || tools.iter().any(|t| t.name == name || t.folder == name) {
            continue;
        }
        out.push(MissingTool {
            app_id: g.app_id.clone(),
            game: g.name.clone(),
            tool: friendly(name),
            replacement: replacement_for(name, &tools),
        });
    }
    out
}

#[cfg(test)]
mod version_tests {
    use super::*;

    #[test]
    fn versions_sort_by_number_not_by_letter() {
        assert!(version_key("GE-Proton11-12") > version_key("GE-Proton10-25"));
        assert!(version_key("GE-Proton10-25") > version_key("GE-Proton9-27"));
        assert_eq!(family("GE-Proton11-12"), "ge-proton");
        assert_eq!(family("proton-cachyos-slr"), "cachyos");
        let t = |n: &str| Tool {
            name: n.into(),
            folder: n.into(),
            display: n.into(),
            ..Default::default()
        };
        let tools = vec![
            t("GE-Proton10-25"),
            t("GE-Proton11-12"),
            t("proton-cachyos-slr"),
        ];
        assert_eq!(
            replacement_for("GE-Proton11-11", &tools).unwrap().name,
            "GE-Proton11-12"
        );
        assert_eq!(
            replacement_for("Proton-Tkg", &tools).unwrap().name,
            "proton-cachyos-slr"
        );
        // Valve's numbered Protons, however they're written.
        for n in ["proton_10", "Proton 10.0", "Proton 10.0-4"] {
            assert_eq!(canonical(n), "proton_10");
            assert_eq!(family(n), "valve");
            assert_eq!(generation_of(n), Some(10));
        }
        assert_eq!(canonical("Proton 9.0 (Beta)"), "proton_9");
        assert_eq!(canonical("Proton 6.3"), "proton_63");
        assert_eq!(friendly("proton_63"), "Proton 6.3");
        assert_eq!(friendly("proton_10"), "Proton 10.0");
        assert_eq!(canonical("Proton - Experimental"), "proton_experimental");
        assert_eq!(generation_of("GE-Proton11-12"), Some(11));
        assert_eq!(generation_of("proton-cachyos-11.0-20261015-slr"), Some(11));
        assert_eq!(generation_of("proton-cachyos-slr"), None);
        assert!(steam_managed("proton_9") && !steam_managed("GE-Proton11-11"));
    }
}
