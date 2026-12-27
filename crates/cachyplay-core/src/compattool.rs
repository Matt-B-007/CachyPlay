// SPDX-License-Identifier: GPL-3.0-or-later
//! CachyPlay as a Steam compatibility tool (experimental).
//!
//! Normally CachyPlay runs through a game's launch options, and Steam only reads those (and its
//! Proton setting) when it starts, so turning CachyPlay on or switching Proton waits for Steam to
//! close. As a compatibility tool, CachyPlay appears in Steam's Properties → Compatibility menu
//! next to Proton. Picking it there turns CachyPlay on (Steam saves that itself, no restart), and
//! from then on CachyPlay chooses which Proton runs the game, so switching Proton is instant.
//!
//! How it runs: Steam calls `cachyplay-compat <verb> <game> <args>` on the host. CachyPlay picks
//! the Proton for the game, reads that Proton's own toolmanifest.vdf to see which Steam Linux
//! Runtime it needs (sniper for current ones, soldier for old ones), and starts it the way Steam
//! would: `<runtime>/_v2-entry-point --verb=<verb> -- <proton>/proton <verb> <game> <args>`. For
//! the game itself (`waitforexitandrun`) that goes through CachyPlay's launch helper, so fixes,
//! records and crash checks work as with launch options.

use crate::compat::{family, version_key, Tool};
use crate::manage::{read_json, write_json};
use crate::paths::Paths;
use crate::vdf::Doc;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// Steam's internal name for the tool, written to config.vdf when a game is set to it.
pub const NAME: &str = "cachyplay";
/// Its folder in compatibilitytools.d.
pub const FOLDER: &str = "CachyPlay";
/// The script Steam runs.
pub const SCRIPT: &str = "cachyplay-compat";
/// Set for the game by `compat-run`, so the launch helper records which Proton it ran on (Steam's
/// log only shows CachyPlay's script).
pub const TOOL_ENV: &str = "CACHYPLAY_COMPAT_TOOL";

pub fn dir(steam_root: &Path) -> PathBuf {
    steam_root.join("compatibilitytools.d").join(FOLDER)
}

pub fn is_installed(steam_root: &Path) -> bool {
    dir(steam_root).join("toolmanifest.vdf").is_file()
}

/// A path inside single quotes for sh.
fn sh_quote(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"))
}

/// The three files Steam needs: the tool's name, how to run it, and the script.
pub fn files(bin: &Path) -> [(&'static str, String); 3] {
    [
        (
            "compatibilitytool.vdf",
            format!(
                "\"compatibilitytools\"\n{{\n  \"compat_tools\"\n  {{\n    \"{NAME}\"\n    {{\n      \"install_path\" \".\"\n      \"display_name\" \"CachyPlay\"\n      \"from_oslist\" \"windows\"\n      \"to_oslist\" \"linux\"\n    }}\n  }}\n}}\n"
            ),
        ),
        // No require_tool_appid: the script runs on the host, and CachyPlay starts the runtime the
        // chosen Proton asks for.
        (
            "toolmanifest.vdf",
            format!("\"manifest\"\n{{\n  \"version\" \"2\"\n  \"commandline\" \"/{SCRIPT} %verb%\"\n}}\n"),
        ),
        (
            SCRIPT,
            format!(
                "#!/bin/sh\n# SPDX-License-Identifier: GPL-3.0-or-later\n# Steam runs this for games set to \"CachyPlay\" in Properties > Compatibility.\nbin={}\nif [ -x \"$bin\" ]; then exec \"$bin\" compat-run \"$@\"; fi\necho \"CachyPlay isn't installed at $bin. Pick a Proton version in the game's Steam Properties > Compatibility.\" >&2\nexit 1\n",
                sh_quote(bin)
            ),
        ),
    ]
}

/// Put the tool in Steam's compatibilitytools.d. Steam lists it after its next start.
pub fn install(steam_root: &Path, bin: &Path) -> Result<()> {
    let d = dir(steam_root);
    fs::create_dir_all(&d).with_context(|| format!("creating {}", d.display()))?;
    for (name, text) in files(bin) {
        crate::fsutil::atomic_write(&d.join(name), text.as_bytes())?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(d.join(SCRIPT), fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Take it out again. Games still set to it fall back to what Steam does for a missing tool, so
/// the window says to pick a Proton for them first.
pub fn uninstall(steam_root: &Path) -> Result<()> {
    let d = dir(steam_root);
    if d.exists() {
        fs::remove_dir_all(&d).with_context(|| format!("removing {}", d.display()))?;
    }
    Ok(())
}

/// Games set to CachyPlay in Steam's Compatibility menu.
pub fn games_using(mapping: &std::collections::HashMap<String, String>) -> Vec<String> {
    let mut v: Vec<String> = mapping
        .iter()
        .filter(|(_, n)| n.as_str() == NAME)
        .map(|(id, _)| id.clone())
        .collect();
    v.sort();
    v
}

/* ---------- which Proton runs a game ---------- */

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
struct Choice {
    /// Steam's internal name of the Proton chosen for this game.
    tool: String,
    /// When (RFC 3339), so the status steps know which starts came after it.
    at: String,
    /// The Proton the game ran on before this choice, so Undo puts that one back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before: Option<String>,
}

fn choice_file(paths: &Paths, app_id: &str) -> PathBuf {
    paths
        .data
        .join("compat-tool-choice")
        .join(format!("{app_id}.json"))
}

/// Run this game on `tool` from its next start. Steam doesn't need to close.
pub fn choose(paths: &Paths, app_id: &str, tool: &str) -> Result<()> {
    // What it ran on until now: an earlier choice's own "before", else its last start's Proton.
    let earlier: Option<Choice> = read_json(&choice_file(paths, app_id));
    let before = match earlier {
        Some(c) => c.before.or(Some(c.tool)),
        None => last_tool(paths, app_id),
    }
    .filter(|b| b != tool);
    write_json(
        &choice_file(paths, app_id),
        &Choice {
            tool: tool.into(),
            at: crate::clock::now_rfc3339(),
            before,
        },
    )
}

/// The Proton (folder name) the game's last start through the compatibility tool ran on.
pub fn last_tool(paths: &Paths, app_id: &str) -> Option<String> {
    runs(paths)
        .into_iter()
        .rev()
        .find(|r| r.app_id == app_id)
        .map(|r| r.tool)
}

/// Undo a choice: back to the Proton the game ran on before it (kept as its choice, so nothing
/// else picks a different one), or to the usual pick when there was none.
pub fn clear(paths: &Paths, app_id: &str) -> Result<()> {
    let f = choice_file(paths, app_id);
    let earlier: Option<Choice> = read_json(&f);
    match earlier.and_then(|c| c.before) {
        Some(before) => write_json(
            &f,
            &Choice {
                tool: before,
                at: crate::clock::now_rfc3339(),
                before: None,
            },
        ),
        None => {
            if f.exists() {
                fs::remove_file(f)?;
            }
            Ok(())
        }
    }
}

/// The Proton the game was on before CachyPlay's choice (what Undo puts back), if known.
pub fn chosen_before(paths: &Paths, app_id: &str) -> Option<String> {
    let c: Choice = read_json(&choice_file(paths, app_id))?;
    c.before
}

/// The Proton chosen for this game in CachyPlay, and when.
pub fn chosen(paths: &Paths, app_id: &str) -> Option<(String, String)> {
    let c: Choice = read_json(&choice_file(paths, app_id))?;
    Some((c.tool, c.at))
}

fn avoid_file(paths: &Paths, app_id: &str) -> PathBuf {
    paths
        .data
        .join("compat-tool-avoid")
        .join(format!("{app_id}.json"))
}

/// Remember the Protons this game crashed on (folder names), so that without a choice of its own
/// it doesn't start on one of them. Written when CachyPlay looks at the game; only when it changes.
pub fn set_avoid(paths: &Paths, app_id: &str, tools: &[String]) -> Result<()> {
    let mut list = tools.to_vec();
    list.sort();
    list.dedup();
    if avoid(paths, app_id) == list {
        return Ok(());
    }
    let f = avoid_file(paths, app_id);
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    write_json(&f, &list)
}

pub fn avoid(paths: &Paths, app_id: &str) -> Vec<String> {
    read_json(&avoid_file(paths, app_id)).unwrap_or_default()
}

fn first_pick_file(paths: &Paths, app_id: &str) -> PathBuf {
    paths
        .data
        .join("compat-tool-first-pick")
        .join(format!("{app_id}.json"))
}

/// The Proton suggested for a game before its first start (see protonpick.rs). A game set to
/// CachyPlay in Steam starts on it when it has no choice or earlier run of its own.
pub fn set_first_pick(paths: &Paths, app_id: &str, tool: &str) -> Result<()> {
    if first_pick(paths, app_id).as_deref() == Some(tool) {
        return Ok(());
    }
    let f = first_pick_file(paths, app_id);
    if let Some(d) = f.parent() {
        fs::create_dir_all(d)?;
    }
    write_json(&f, &tool)
}

pub fn first_pick(paths: &Paths, app_id: &str) -> Option<String> {
    read_json(&first_pick_file(paths, app_id))
}

/// The Proton a game set to CachyPlay runs on: its own choice, else the newest proton-cachyos,
/// GE-Proton or Proton Experimental installed that it hasn't crashed on (any, if it crashed on all
/// of them). Never CachyPlay itself.
pub fn resolve(paths: &Paths, app_id: &str, tools: &[Tool]) -> Option<Tool> {
    let all: Vec<&Tool> = tools.iter().filter(|t| t.name != NAME).collect();
    let installed = |name: &str| {
        all.iter()
            .find(|t| t.name == name || t.folder == name)
            .map(|t| (*t).clone())
    };
    if let Some((name, _)) = chosen(paths, app_id) {
        if let Some(t) = installed(&name) {
            return Some(t);
        }
    }
    // Never a different Proton on its own: the one the last start ran on, while it's installed.
    if let Some(t) = last_tool(paths, app_id).and_then(|n| installed(&n)) {
        return Some(t);
    }
    let bad = avoid(paths, app_id);
    // The suggestion worked out from the game's files and this PC, when there's no run yet.
    if let Some(t) = first_pick(paths, app_id).and_then(|n| installed(&n)) {
        let crashed = bad.iter().any(|b| {
            crate::compat::friendly(b).eq_ignore_ascii_case(&crate::compat::friendly(&t.name))
        });
        if !crashed {
            return Some(t);
        }
    }
    let same = |a: &str, b: &str| {
        crate::compat::friendly(a).eq_ignore_ascii_case(&crate::compat::friendly(b))
    };
    let fresh: Vec<&Tool> = all
        .iter()
        .copied()
        .filter(|t| !bad.iter().any(|b| same(b, &t.folder) || same(b, &t.name)))
        .collect();
    let usable = if fresh.is_empty() { all } else { fresh };
    for fam in ["cachyos", "ge-proton", "experimental", "valve"] {
        if let Some(t) = usable
            .iter()
            .filter(|t| family(&t.name) == fam)
            .max_by(|a, b| version_key(&a.name).cmp(&version_key(&b.name)))
        {
            return Some((*t).clone());
        }
    }
    usable.first().map(|t| (*t).clone())
}

/// For a game set to CachyPlay in Steam's Compatibility menu: the Proton CachyPlay runs it on, by
/// its friendly name ("GE-Proton 11-16"). None for any other game, or when no Proton is installed.
pub fn running(ctx: &crate::manage::Ctx, app_id: &str) -> Option<String> {
    if ctx.steam.compat_tool(app_id).as_deref() != Some(NAME) {
        return None;
    }
    let tools = crate::compat::installed(&ctx.steam.root, &ctx.steam.library_folders());
    resolve(&ctx.paths, app_id, &tools).map(|t| t.display)
}

/// One start through CachyPlay as Steam's compatibility tool: when, for which game, on which
/// Proton (folder name). Kept because a launch record made by CachyPlay in the launch options as
/// well runs before the tool picks the Proton, so it can't say which one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolRun {
    pub app_id: String,
    /// RFC 3339.
    pub at: String,
    pub tool: String,
}

const RUNS_KEPT: usize = 200;

fn runs_file(paths: &Paths) -> PathBuf {
    paths.state.join("compat-tool-runs.json")
}

pub fn record_run(paths: &Paths, app_id: &str, tool: &str) -> Result<()> {
    let mut all = runs(paths);
    all.push(ToolRun {
        app_id: app_id.into(),
        at: crate::clock::now_rfc3339(),
        tool: tool.into(),
    });
    let cut = all.len().saturating_sub(RUNS_KEPT);
    fs::create_dir_all(&paths.state)?;
    write_json(&runs_file(paths), &all[cut..].to_vec())
}

pub fn runs(paths: &Paths) -> Vec<ToolRun> {
    read_json(&runs_file(paths)).unwrap_or_default()
}

/// Starts Steam's log can't name a Proton for (CachyPlay's script was in front): take it from
/// CachyPlay's own records of the start, matched by game and start time.
pub fn fill_tools(
    sessions: &mut [crate::crashmatch::Session],
    launches: &[crate::wrapper::LaunchRecord],
    tool_runs: &[ToolRun],
) {
    let near = |s: &crate::crashmatch::Session, at: &str| {
        crate::clock::wall(at)
            .is_some_and(|t| crate::clock::between(s.start, t).as_secs().abs() <= 120)
    };
    // Steam's log names CachyPlay itself for these starts; the Proton is in CachyPlay's records.
    for s in sessions.iter_mut().filter(|s| {
        s.tool
            .as_deref()
            .is_none_or(|t| t.eq_ignore_ascii_case(NAME) || t.eq_ignore_ascii_case("CachyPlay"))
    }) {
        let from_runs = tool_runs
            .iter()
            .find(|r| r.app_id == s.app_id && near(s, &r.at))
            .map(|r| r.tool.clone());
        let from_launches = || {
            launches
                .iter()
                .find(|l| l.app_id == s.app_id && l.tool.is_some() && near(s, &l.started_at))
                .and_then(|l| l.tool.clone())
        };
        if let Some(t) = from_runs.or_else(from_launches) {
            s.tool = Some(t);
        }
    }
}

/* ---------- starting it ---------- */

/// What a Proton's toolmanifest.vdf says: how to run it, and which runtime it needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    /// "/proton %verb%"
    pub commandline: String,
    /// "1628350" (sniper), "1391110" (soldier), or None for none.
    pub runtime: Option<String>,
}

pub fn manifest(tool_dir: &Path) -> Option<Manifest> {
    let text = fs::read_to_string(tool_dir.join("toolmanifest.vdf")).ok()?;
    let doc = Doc::parse(&text).ok()?;
    Some(Manifest {
        commandline: doc.get_str(&["manifest", "commandline"])?.to_string(),
        runtime: doc
            .get_str(&["manifest", "require_tool_appid"])
            .map(str::to_string),
    })
}

/// Where a Steam Linux Runtime (an app Steam installs) lives.
pub fn runtime_dir(libraries: &[PathBuf], app_id: &str) -> Option<PathBuf> {
    for lib in libraries {
        let acf = lib.join(format!("steamapps/appmanifest_{app_id}.acf"));
        let Ok(text) = fs::read_to_string(&acf) else {
            continue;
        };
        let Ok(doc) = Doc::parse(&text) else { continue };
        let Some(dir) = doc.get_str(&["AppState", "installdir"]) else {
            continue;
        };
        let p = lib.join("steamapps/common").join(dir);
        if p.join("_v2-entry-point").is_file() {
            return Some(p);
        }
    }
    None
}

/// The command Steam would run for this Proton: through its runtime when it needs one.
pub fn command(
    tool_dir: &Path,
    m: &Manifest,
    runtime: Option<&Path>,
    verb: &str,
    rest: &[OsString],
) -> Result<Vec<OsString>> {
    let mut tool_cmd: Vec<OsString> = Vec::new();
    for (i, part) in m.commandline.split_whitespace().enumerate() {
        let part = part.replace("%verb%", verb);
        tool_cmd.push(if i == 0 {
            // "/proton" is relative to the tool's folder.
            tool_dir.join(part.trim_start_matches('/')).into_os_string()
        } else {
            part.into()
        });
    }
    if tool_cmd.is_empty() {
        bail!("the Proton's toolmanifest.vdf has no commandline");
    }
    let mut out: Vec<OsString> = Vec::new();
    match (&m.runtime, runtime) {
        (None, _) => {}
        (Some(_), Some(rt)) => {
            out.push(rt.join("_v2-entry-point").into_os_string());
            out.push(format!("--verb={verb}").into());
            out.push("--".into());
        }
        (Some(id), None) => bail!(
            "this Proton needs the Steam Linux Runtime (app {id}), which isn't installed. Pick it once for any game in Steam, or choose another Proton in CachyPlay."
        ),
    }
    out.extend(tool_cmd);
    out.extend(rest.iter().cloned());
    Ok(out)
}

/// `cachyplay compat-run <verb> <args>`: what Steam runs for a game set to CachyPlay. Returns the
/// exit code. Anything that goes wrong is written where Steam shows it, and to CachyPlay's log.
pub fn run(paths: &Paths, args: Vec<OsString>) -> i32 {
    let fail = |msg: String| {
        eprintln!("CachyPlay: {msg}");
        crate::wrapper::log(paths, &format!("compat-run: {msg}"));
        1
    };
    let Some(verb) = args.first().and_then(|v| v.to_str()).map(str::to_string) else {
        return fail("Steam gave no verb".into());
    };
    let rest = &args[1..];
    let Ok(steam) = crate::steam::Steam::locate(&paths.home) else {
        return fail("Steam wasn't found".into());
    };
    let libraries = steam.library_folders();
    let tools = crate::compat::installed(&steam.root, &libraries);
    let app_id = crate::wrapper::app_id_from_env().unwrap_or_default();
    // Not CachyOS: the game still starts, on the Proton it would get, but without CachyPlay's
    // fixes, records or first pick.
    let cachyos = crate::os::is_cachyos();
    // A game never settled yet (see advice::settle) gets its first-pick Proton worked out now,
    // quickly: the rest waits until the game closes.
    if cachyos
        && verb == "waitforexitandrun"
        && !app_id.is_empty()
        && first_pick(paths, &app_id).is_none()
    {
        if let Ok(ctx) = crate::manage::Ctx::new(paths.clone()) {
            if let Some(g) = ctx.steam.find_game(&app_id) {
                crate::advice::settle_first_pick(&ctx, &g);
            }
        }
    }
    let Some(tool) = resolve(paths, &app_id, &tools) else {
        return fail("no Proton is installed for CachyPlay to run the game with".into());
    };
    let Some(m) = manifest(&tool.path) else {
        return fail(format!("{} has no toolmanifest.vdf", tool.display));
    };
    let rt = m
        .runtime
        .as_deref()
        .and_then(|id| runtime_dir(&libraries, id));
    let cmd = match command(&tool.path, &m, rt.as_deref(), &verb, rest) {
        Ok(c) => c,
        Err(e) => return fail(format!("{e:#}")),
    };
    // pressure-vessel only shows the container the folders Steam lists here.
    let mut tool_paths = vec![tool.path.to_string_lossy().into_owned()];
    if let Some(r) = &rt {
        tool_paths.push(r.to_string_lossy().into_owned());
    }
    std::env::set_var("STEAM_COMPAT_TOOL_PATHS", tool_paths.join(":"));
    std::env::set_var(TOOL_ENV, &tool.folder);
    if cachyos && verb == "waitforexitandrun" && !app_id.is_empty() {
        let _ = record_run(paths, &app_id, &tool.folder);
    }
    // The game itself goes through the launch helper (fixes, records, crash checks), unless the
    // launch options already put CachyPlay in front of Steam's command.
    if cachyos
        && verb == "waitforexitandrun"
        && std::env::var_os(crate::wrapper::WRAPPED_ENV).is_none()
    {
        return crate::wrapper::run(paths, cmd);
    }
    match std::process::Command::new(&cmd[0]).args(&cmd[1..]).status() {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => fail(format!("couldn't start {}: {e}", tool.display)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_choice_it_skips_protons_the_game_crashed_on() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(dir.path());
        let t = |n: &str| Tool {
            name: n.into(),
            folder: n.into(),
            display: n.into(),
            path: dir.path().join(n),
        };
        let tools = vec![
            t("proton-cachyos-slr"),
            t("GE-Proton11-16-x86_64"),
            t("GE-Proton11-14"),
        ];
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "proton-cachyos-slr");
        set_avoid(
            &p,
            "1",
            &["proton-cachyos-slr".into(), "GE-Proton11-16".into()],
        )
        .unwrap();
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "GE-Proton11-14");
        // Crashed on all of them: still starts, on the usual one.
        set_avoid(
            &p,
            "1",
            &tools.iter().map(|x| x.name.clone()).collect::<Vec<_>>(),
        )
        .unwrap();
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "proton-cachyos-slr");
        // A choice of its own always wins.
        choose(&p, "1", "GE-Proton11-16-x86_64").unwrap();
        assert_eq!(
            resolve(&p, "1", &tools).unwrap().name,
            "GE-Proton11-16-x86_64"
        );
    }

    /// Once a game has run, it stays on that Proton: a crash never moves it to another one on its
    /// own, and Undo of a switch puts back the one it ran on before.
    #[test]
    fn a_game_stays_on_its_proton_and_undo_puts_the_old_one_back() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(dir.path());
        let t = |n: &str| Tool {
            name: n.into(),
            folder: n.into(),
            display: n.into(),
            path: dir.path().join(n),
        };
        let tools = vec![
            t("proton-cachyos-slr"),
            t("GE-Proton11-15"),
            t("GE-Proton11-14"),
        ];
        record_run(&p, "1", "proton-cachyos-slr").unwrap();
        // It crashed on it: still the same Proton next time.
        set_avoid(&p, "1", &["proton-cachyos-slr".into()]).unwrap();
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "proton-cachyos-slr");
        // Switch to GE-Proton11-15, run once, then undo: back on proton-cachyos-slr.
        choose(&p, "1", "GE-Proton11-15").unwrap();
        record_run(&p, "1", "GE-Proton11-15").unwrap();
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "GE-Proton11-15");
        clear(&p, "1").unwrap();
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "proton-cachyos-slr");
        // Two switches in a row, then undo: back to the first one, not the one in between.
        choose(&p, "1", "GE-Proton11-15").unwrap();
        choose(&p, "1", "GE-Proton11-14").unwrap();
        clear(&p, "1").unwrap();
        assert_eq!(resolve(&p, "1", &tools).unwrap().name, "proton-cachyos-slr");
    }

    fn tool(dir: &Path, name: &str, manifest: &str) -> Tool {
        let d = dir.join(name);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("toolmanifest.vdf"), manifest).unwrap();
        fs::write(d.join("proton"), "").unwrap();
        Tool {
            name: name.into(),
            folder: name.into(),
            display: name.into(),
            path: d,
        }
    }

    #[test]
    fn steam_gets_a_tool_that_calls_cachyplay() {
        let [(n1, vdf), (n2, manifest), (n3, script)] =
            files(Path::new("/home/u/.local/bin/cachyplay"));
        assert_eq!(
            (n1, n2, n3),
            ("compatibilitytool.vdf", "toolmanifest.vdf", SCRIPT)
        );
        let doc = Doc::parse(&vdf).unwrap();
        assert_eq!(
            doc.get_str(&["compatibilitytools", "compat_tools", NAME, "display_name"]),
            Some("CachyPlay")
        );
        let doc = Doc::parse(&manifest).unwrap();
        assert_eq!(
            doc.get_str(&["manifest", "commandline"]),
            Some("/cachyplay-compat %verb%")
        );
        // Runs on the host: no runtime of its own.
        assert_eq!(doc.get_str(&["manifest", "require_tool_appid"]), None);
        assert!(script.contains("exec \"$bin\" compat-run \"$@\""));
        assert!(script.contains("bin='/home/u/.local/bin/cachyplay'"));
    }

    #[test]
    fn the_chosen_proton_runs_through_its_own_runtime() {
        let base = std::env::temp_dir().join(format!("cp-compat-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let sniper = "\"manifest\"\n{\n \"version\" \"2\"\n \"commandline\" \"/proton %verb%\"\n \"require_tool_appid\" \"1628350\"\n}\n";
        let ge = tool(&base, "GE-Proton11-12", sniper);
        let old = tool(&base, "GE-Proton11-11", sniper);
        let cachy = tool(&base, "proton-cachyos-slr", sniper);
        let lib = base.join("lib");
        fs::create_dir_all(lib.join("steamapps/common/SteamLinuxRuntime_sniper")).unwrap();
        fs::write(
            lib.join("steamapps/common/SteamLinuxRuntime_sniper/_v2-entry-point"),
            "",
        )
        .unwrap();
        fs::write(
            lib.join("steamapps/appmanifest_1628350.acf"),
            "\"AppState\"\n{\n \"installdir\" \"SteamLinuxRuntime_sniper\"\n}\n",
        )
        .unwrap();
        let paths = Paths::isolated(&base.join("home"));
        let tools = vec![old.clone(), ge.clone(), cachy.clone()];
        // Default: the newest proton-cachyos, then GE-Proton.
        assert_eq!(
            resolve(&paths, "7", &tools).unwrap().name,
            "proton-cachyos-slr"
        );
        choose(&paths, "7", "GE-Proton11-12").unwrap();
        assert_eq!(resolve(&paths, "7", &tools).unwrap().name, "GE-Proton11-12");
        // A chosen Proton that's gone: the default again.
        choose(&paths, "7", "GE-Proton9-1").unwrap();
        assert_eq!(
            resolve(&paths, "7", &tools).unwrap().name,
            "proton-cachyos-slr"
        );

        let m = manifest(&ge.path).unwrap();
        assert_eq!(m.runtime.as_deref(), Some("1628350"));
        let rt = runtime_dir(std::slice::from_ref(&lib), "1628350").unwrap();
        let cmd = command(
            &ge.path,
            &m,
            Some(&rt),
            "waitforexitandrun",
            &["Game.exe".into(), "-dx11".into()],
        )
        .unwrap();
        let text: Vec<String> = cmd
            .iter()
            .map(|c| c.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            text,
            vec![
                rt.join("_v2-entry-point").to_string_lossy().into_owned(),
                "--verb=waitforexitandrun".into(),
                "--".into(),
                ge.path.join("proton").to_string_lossy().into_owned(),
                "waitforexitandrun".into(),
                "Game.exe".into(),
                "-dx11".into(),
            ]
        );
        // Runtime missing: a clear message, not a broken command.
        let err = command(&ge.path, &m, None, "waitforexitandrun", &[]).unwrap_err();
        assert!(format!("{err}").contains("Steam Linux Runtime"));
        let _ = fs::remove_dir_all(&base);
    }
}
