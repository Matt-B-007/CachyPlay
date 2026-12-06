// SPDX-License-Identifier: GPL-3.0-or-later
//! Games from Heroic (Epic, GOG, Amazon and added games) and Lutris, alongside Steam's.
//!
//! Each gets an ID of its own ("heroic-<appName>", "lutris-<slug>") so fixes, history and advice
//! work for them as for Steam games. CachyPlay is turned on the way each launcher allows a program
//! in front of the game: Heroic's wrapper commands (GamesConfig/<appName>.json, "wrapperOptions")
//! and Lutris's command prefix (games/<slug>-<n>.yml, system: prefix_command). Starts are recorded
//! by CachyPlay's launch helper, since there's no Steam log for them. Neither launcher writes these
//! settings back while a game runs, so nothing waits for anything to close.

use crate::manage::{read_json, write_json};
use crate::steam::Game;
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const HEROIC: &str = "heroic-";
pub const LUTRIS: &str = "lutris-";

/// Which launcher a game comes from, by its ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Store {
    Steam,
    Heroic,
    Lutris,
}

pub fn store_of(app_id: &str) -> Store {
    if app_id.starts_with(HEROIC) {
        Store::Heroic
    } else if app_id.starts_with(LUTRIS) {
        Store::Lutris
    } else {
        Store::Steam
    }
}

/// "Steam", "Heroic" or "Lutris": where the player starts the game.
pub fn launcher_name(app_id: &str) -> &'static str {
    match store_of(app_id) {
        Store::Steam => "Steam",
        Store::Heroic => "Heroic",
        Store::Lutris => "Lutris",
    }
}

/// Not a Steam game.
pub fn is_other(app_id: &str) -> bool {
    store_of(app_id) != Store::Steam
}

/// Heroic's folders: the native install, then the Flatpak.
fn heroic_dirs(home: &Path) -> Vec<PathBuf> {
    [
        home.join(".config/heroic"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ]
    .into_iter()
    .filter(|d| d.is_dir())
    .collect()
}

/// Lutris keeps game files in one of these, by version and install type.
fn lutris_dirs(home: &Path) -> Vec<PathBuf> {
    [
        home.join(".local/share/lutris/games"),
        home.join(".config/lutris/games"),
        home.join(".var/app/net.lutris.Lutris/data/lutris/games"),
        home.join(".var/app/net.lutris.Lutris/config/lutris/games"),
    ]
    .into_iter()
    .filter(|d| d.is_dir())
    .collect()
}

/// A game from another launcher, with what CachyPlay needs to manage it.
#[derive(Debug, Clone)]
pub struct Other {
    pub game: Game,
    pub store: Store,
    /// The launcher's settings file for this game (Heroic's GamesConfig, Lutris's .yml).
    pub config: PathBuf,
    /// Heroic's game ID ("Fortnite", "1207658924") or Lutris's slug.
    pub key: String,
    /// The game's own Linux version.
    pub linux: bool,
    /// Opens the game in its launcher ("heroic://launch/gog/1207658924", "lutris:rungame/slug").
    pub launch_url: String,
}

fn installed_heroic(heroic: &Path) -> Vec<(String, String, PathBuf, bool, &'static str)> {
    // (key, title, install path, linux, runner)
    let mut out = Vec::new();
    // Epic, through Legendary: installed.json maps app name → details with a title.
    if let Some(Value::Object(m)) =
        read_json::<Value>(&heroic.join("legendaryConfig/legendary/installed.json"))
    {
        for (k, v) in m {
            let path = v["install_path"].as_str().unwrap_or_default();
            if path.is_empty() {
                continue;
            }
            let title = v["title"].as_str().unwrap_or(&k).to_string();
            let linux = v["platform"]
                .as_str()
                .is_some_and(|p| p.eq_ignore_ascii_case("linux"));
            out.push((k, title, PathBuf::from(path), linux, "legendary"));
        }
    }
    // GOG: installed.json has no titles; Heroic's library cache does.
    let gog_titles: std::collections::HashMap<String, String> =
        read_json::<Value>(&heroic.join("store_cache/gog_library.json"))
            .and_then(|v| v["games"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|g| {
                Some((
                    g["app_name"].as_str()?.to_string(),
                    g["title"].as_str()?.to_string(),
                ))
            })
            .collect();
    if let Some(list) = read_json::<Value>(&heroic.join("gog_store/installed.json"))
        .and_then(|v| v["installed"].as_array().cloned())
    {
        for g in list {
            let (Some(k), Some(path)) = (g["appName"].as_str(), g["install_path"].as_str()) else {
                continue;
            };
            let title = gog_titles
                .get(k)
                .cloned()
                .unwrap_or_else(|| folder_name(path));
            let linux = g["platform"]
                .as_str()
                .is_some_and(|p| p.eq_ignore_ascii_case("linux"));
            out.push((k.to_string(), title, PathBuf::from(path), linux, "gog"));
        }
    }
    // Amazon, through Nile.
    let nile_titles: std::collections::HashMap<String, String> =
        read_json::<Value>(&heroic.join("store_cache/nile_library.json"))
            .and_then(|v| v["library"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .filter_map(|g| {
                Some((
                    g["app_name"].as_str()?.to_string(),
                    g["title"].as_str()?.to_string(),
                ))
            })
            .collect();
    if let Some(Value::Array(list)) =
        read_json::<Value>(&heroic.join("nile_config/nile/installed.json"))
    {
        for g in list {
            let (Some(k), Some(path)) = (g["id"].as_str(), g["path"].as_str()) else {
                continue;
            };
            let title = nile_titles
                .get(k)
                .cloned()
                .unwrap_or_else(|| folder_name(path));
            out.push((k.to_string(), title, PathBuf::from(path), false, "nile"));
        }
    }
    // Games added to Heroic by hand.
    if let Some(list) = read_json::<Value>(&heroic.join("sideload_apps/library.json"))
        .and_then(|v| v["games"].as_array().cloned())
    {
        for g in list {
            let (Some(k), Some(title)) = (g["app_name"].as_str(), g["title"].as_str()) else {
                continue;
            };
            let exe = g["install"]["executable"].as_str().unwrap_or_default();
            let dir = g["folder_name"]
                .as_str()
                .map(PathBuf::from)
                .or_else(|| Path::new(exe).parent().map(Path::to_path_buf))
                .unwrap_or_default();
            let linux = g["install"]["platform"]
                .as_str()
                .is_some_and(|p| p.eq_ignore_ascii_case("linux"));
            out.push((k.to_string(), title.to_string(), dir, linux, "sideload"));
        }
    }
    out
}

fn folder_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn heroic_games(home: &Path) -> Vec<Other> {
    let mut out = Vec::new();
    for dir in heroic_dirs(home) {
        for (key, title, install, linux, runner) in installed_heroic(&dir) {
            let id = format!("{HEROIC}{key}");
            if out.iter().any(|o: &Other| o.game.app_id == id) {
                continue;
            }
            out.push(Other {
                game: Game {
                    app_id: id,
                    name: title,
                    library: install.parent().map(Path::to_path_buf).unwrap_or_default(),
                    install_dir: install,
                    build_id: String::new(),
                    last_updated: None,
                },
                store: Store::Heroic,
                config: dir.join("GamesConfig").join(format!("{key}.json")),
                launch_url: format!("heroic://launch/{runner}/{key}"),
                key,
                linux,
            });
        }
    }
    out
}

/// "the-witcher-3-wild-hunt-1712345678.yml" → ("the-witcher-3-wild-hunt", "The Witcher 3 Wild Hunt").
fn lutris_slug(file: &str) -> Option<(String, String)> {
    let stem = file.strip_suffix(".yml")?;
    let slug = match stem.rsplit_once('-') {
        Some((s, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => s,
        _ => stem,
    };
    let name = slug
        .split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some((slug.to_string(), name))
}

/// The value of `key:` inside a top-level `section:` of a Lutris .yml (one level deep is all
/// Lutris writes for these).
fn yml_get(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in text.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') && !line.trim().is_empty() {
            inside = line.trim_end() == format!("{section}:");
            continue;
        }
        if inside {
            if let Some(v) = line.trim().strip_prefix(&format!("{key}:")) {
                let v = v.trim().trim_matches(|c| c == '\'' || c == '"');
                return (!v.is_empty()).then(|| v.to_string());
            }
        }
    }
    None
}

/// Set (or with None remove) `key:` inside `section:`, adding the section if needed. Everything
/// else in the file stays as it was.
fn yml_set(text: &str, section: &str, key: &str, value: Option<&str>) -> String {
    let head = format!("{section}:");
    let line_for = |v: &str| format!("  {key}: {v}");
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    let mut found_section = false;
    let mut done = false;
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let top = !line.starts_with(' ') && !line.starts_with('\t') && !line.trim().is_empty();
        if top {
            if inside && !done {
                if let Some(v) = value {
                    out.push(line_for(v));
                }
                done = true;
            }
            inside = line.trim_end() == head;
            found_section |= inside;
            out.push(line.to_string());
            continue;
        }
        if inside && line.trim().starts_with(&format!("{key}:")) {
            if let Some(v) = value {
                out.push(line_for(v));
            }
            done = true;
            continue;
        }
        out.push(line.to_string());
        if inside && !done && i + 1 == lines.len() {
            if let Some(v) = value {
                out.push(line_for(v));
            }
            done = true;
        }
    }
    if !found_section {
        if let Some(v) = value {
            out.push(head);
            out.push(line_for(v));
        }
    } else if inside && !done {
        if let Some(v) = value {
            out.push(line_for(v));
        }
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

fn lutris_games(home: &Path) -> Vec<Other> {
    let mut out = Vec::new();
    for dir in lutris_dirs(home) {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            let Some((slug, name)) = lutris_slug(&file) else {
                continue;
            };
            let id = format!("{LUTRIS}{slug}");
            if out.iter().any(|o: &Other| o.game.app_id == id) {
                continue;
            }
            let Ok(text) = fs::read_to_string(e.path()) else {
                continue;
            };
            let exe = yml_get(&text, "game", "exe").unwrap_or_default();
            let prefix = yml_get(&text, "game", "prefix");
            let install = yml_get(&text, "game", "working_dir")
                .map(PathBuf::from)
                .or_else(|| Path::new(&exe).parent().map(Path::to_path_buf))
                .unwrap_or_default();
            let linux = prefix.is_none()
                && yml_get(&text, "wine", "version").is_none()
                && !exe.to_ascii_lowercase().ends_with(".exe");
            out.push(Other {
                game: Game {
                    app_id: id,
                    name,
                    library: install.parent().map(Path::to_path_buf).unwrap_or_default(),
                    install_dir: install,
                    build_id: String::new(),
                    last_updated: None,
                },
                store: Store::Lutris,
                config: e.path(),
                launch_url: format!("lutris:rungame/{slug}"),
                key: slug,
                linux,
            });
        }
    }
    out
}

/// Every Heroic and Lutris game installed.
pub fn all(home: &Path) -> Vec<Other> {
    let mut v = heroic_games(home);
    v.extend(lutris_games(home));
    v
}

pub fn games(home: &Path) -> Vec<Game> {
    all(home).into_iter().map(|o| o.game).collect()
}

pub fn find(home: &Path, app_id: &str) -> Option<Other> {
    if !is_other(app_id) {
        return None;
    }
    all(home).into_iter().find(|o| o.game.app_id == app_id)
}

/// The command each launcher puts in front of the game.
pub fn helper_command(bin: &Path, app_id: &str) -> String {
    format!("{} run --app {app_id} --", bin.display())
}

fn is_ours(text: &str) -> bool {
    text.contains("cachyplay") && text.contains(" run --app ")
}

/// Heroic's settings for one game (the object under its key in GamesConfig/<key>.json).
fn heroic_settings(o: &Other) -> Option<Value> {
    let v: Value = read_json(&o.config)?;
    v.get(&o.key).cloned()
}

fn write_heroic_settings(o: &Other, settings: Value) -> Result<()> {
    let mut v: Value =
        read_json(&o.config).context("Heroic's settings for this game weren't readable")?;
    v[&o.key] = settings;
    write_json(&o.config, &v)
}

/// Whether CachyPlay is in front of this game.
pub fn is_on(o: &Other) -> bool {
    match o.store {
        Store::Heroic => heroic_settings(o)
            .and_then(|s| s["wrapperOptions"].as_array().cloned())
            .unwrap_or_default()
            .iter()
            .any(|w| {
                is_ours(&format!(
                    "{} {}",
                    w["exe"].as_str().unwrap_or_default(),
                    w["args"].as_str().unwrap_or_default()
                ))
            }),
        Store::Lutris => fs::read_to_string(&o.config)
            .ok()
            .and_then(|t| yml_get(&t, "system", "prefix_command"))
            .is_some_and(|p| is_ours(&p)),
        Store::Steam => false,
    }
}

/// Put CachyPlay in front of the game. Wrappers the player already had stay, after it.
pub fn turn_on(o: &Other, bin: &Path) -> Result<bool> {
    if is_on(o) {
        return Ok(false);
    }
    match o.store {
        Store::Heroic => {
            let Some(mut s) = heroic_settings(o) else {
                bail!("Open {}'s settings in Heroic once (right-click → Settings), so Heroic writes them, then try again.", o.game.name);
            };
            let mut list = s["wrapperOptions"].as_array().cloned().unwrap_or_default();
            list.insert(
                0,
                json!({ "exe": bin.display().to_string(), "args": format!("run --app {} --", o.game.app_id) }),
            );
            s["wrapperOptions"] = Value::Array(list);
            write_heroic_settings(o, s)?;
        }
        Store::Lutris => {
            let text = fs::read_to_string(&o.config)?;
            let theirs = yml_get(&text, "system", "prefix_command");
            let cmd = match theirs {
                Some(t) => format!("{} {t}", helper_command(bin, &o.game.app_id)),
                None => helper_command(bin, &o.game.app_id),
            };
            crate::fsutil::atomic_write(
                &o.config,
                yml_set(&text, "system", "prefix_command", Some(&cmd)).as_bytes(),
            )?;
        }
        Store::Steam => bail!("not a Heroic or Lutris game"),
    }
    Ok(true)
}

/// Take CachyPlay out, leaving any wrappers or command prefix the player had.
pub fn turn_off(o: &Other) -> Result<bool> {
    if !is_on(o) {
        return Ok(false);
    }
    match o.store {
        Store::Heroic => {
            let mut s =
                heroic_settings(o).context("Heroic's settings for this game weren't readable")?;
            let list: Vec<Value> = s["wrapperOptions"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|w| {
                    !is_ours(&format!(
                        "{} {}",
                        w["exe"].as_str().unwrap_or_default(),
                        w["args"].as_str().unwrap_or_default()
                    ))
                })
                .collect();
            s["wrapperOptions"] = Value::Array(list);
            write_heroic_settings(o, s)?;
        }
        Store::Lutris => {
            let text = fs::read_to_string(&o.config)?;
            let cur = yml_get(&text, "system", "prefix_command").unwrap_or_default();
            // "…/cachyplay run --app id -- gamemoderun" → "gamemoderun".
            let rest = cur
                .split_once(" -- ")
                .map(|x| x.1.trim().to_string())
                .unwrap_or_default();
            let rest = if cur.trim_end().ends_with(" --") {
                String::new()
            } else {
                rest
            };
            crate::fsutil::atomic_write(
                &o.config,
                yml_set(
                    &text,
                    "system",
                    "prefix_command",
                    (!rest.is_empty()).then_some(rest.as_str()),
                )
                .as_bytes(),
            )?;
        }
        Store::Steam => bail!("not a Heroic or Lutris game"),
    }
    Ok(true)
}

/// The Wine or Proton build the launcher runs the game with, by folder name ("GE-Proton11-16",
/// "wine-ge-8-26-x86_64"). For Heroic's Proton entries that's the folder holding `proton`.
pub fn tool(o: &Other) -> Option<String> {
    match o.store {
        Store::Heroic => {
            let s = heroic_settings(o)?;
            let bin = s["wineVersion"]["bin"].as_str()?;
            let p = Path::new(bin);
            let dir = if p.file_name().is_some_and(|n| n == "proton") {
                p.parent()?
            } else {
                // …/wine-ge-8-26/bin/wine
                p.parent()?.parent()?
            };
            dir.file_name().map(|n| n.to_string_lossy().into_owned())
        }
        Store::Lutris => fs::read_to_string(&o.config)
            .ok()
            .and_then(|t| yml_get(&t, "wine", "version")),
        Store::Steam => None,
    }
}

/// The game's Wine prefix (where its Windows files and saves are).
pub fn prefix(o: &Other) -> Option<PathBuf> {
    let p = match o.store {
        Store::Heroic => heroic_settings(o)?["winePrefix"]
            .as_str()
            .map(PathBuf::from),
        Store::Lutris => fs::read_to_string(&o.config)
            .ok()
            .and_then(|t| yml_get(&t, "game", "prefix"))
            .map(PathBuf::from),
        Store::Steam => None,
    }?;
    // Proton keeps its Wine files one level down.
    Some(if p.join("pfx").is_dir() {
        p.join("pfx")
    } else {
        p
    })
}

/// Whether CachyPlay can switch the game's Proton itself (Heroic can run any Proton in Steam's
/// compatibility tools folder; Lutris's Wine versions are its own, so there it's a manual step).
pub fn can_switch(app_id: &str) -> bool {
    store_of(app_id) == Store::Heroic
}

/// Switch a Heroic game to a Proton. `previous` is what to put back on Undo: the old setting,
/// saved as JSON.
pub fn set_tool(o: &Other, tool: &crate::compat::Tool) -> Result<String> {
    if o.store != Store::Heroic {
        bail!("CachyPlay can only switch Proton for Heroic games; for Lutris, pick it in the game's Runner options");
    }
    let mut s = heroic_settings(o).context("Heroic's settings for this game weren't readable")?;
    let previous = s["wineVersion"].to_string();
    s["wineVersion"] = json!({
        "bin": tool.path.join("proton").display().to_string(),
        "name": format!("Proton - {}", tool.display),
        "type": "proton",
    });
    write_heroic_settings(o, s)?;
    Ok(previous)
}

/// Undo `set_tool`.
pub fn restore_tool(o: &Other, previous: &str) -> Result<()> {
    let mut s = heroic_settings(o).context("Heroic's settings for this game weren't readable")?;
    s["wineVersion"] = serde_json::from_str(previous).unwrap_or(Value::Null);
    write_heroic_settings(o, s)
}

/// Whether a launcher is open (Heroic keeps settings in memory and may write them back).
pub fn heroic_running(proc_root: &Path) -> bool {
    fs::read_dir(proc_root)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| {
            fs::read_to_string(e.path().join("comm"))
                .is_ok_and(|c| c.trim().eq_ignore_ascii_case("heroic"))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(p: &Path, s: &str) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, s).unwrap();
    }

    fn heroic_home(home: &Path) {
        let h = home.join(".config/heroic");
        w(
            &h.join("legendaryConfig/legendary/installed.json"),
            r#"{"Sugar":{"app_name":"Sugar","title":"Hades","install_path":"/games/Hades","platform":"Windows"}}"#,
        );
        w(
            &h.join("gog_store/installed.json"),
            r#"{"installed":[{"appName":"1207658924","install_path":"/games/Witcher 3","platform":"linux"}]}"#,
        );
        w(
            &h.join("store_cache/gog_library.json"),
            r#"{"games":[{"app_name":"1207658924","title":"The Witcher 3"}]}"#,
        );
        w(
            &h.join("GamesConfig/Sugar.json"),
            r#"{"Sugar":{"wrapperOptions":[{"exe":"gamemoderun","args":""}],"winePrefix":"/prefixes/Hades","wineVersion":{"bin":"/home/u/.steam/root/compatibilitytools.d/GE-Proton11-16/proton","name":"Proton - GE-Proton11-16","type":"proton"}},"version":"v0","explicit":true}"#,
        );
    }

    #[test]
    fn lists_heroic_games_and_turns_cachyplay_on_and_off() {
        let dir = tempfile::tempdir().unwrap();
        heroic_home(dir.path());
        let all = all(dir.path());
        let hades = all
            .iter()
            .find(|o| o.game.app_id == "heroic-Sugar")
            .expect("Epic game listed");
        assert_eq!(hades.game.name, "Hades");
        assert_eq!(hades.launch_url, "heroic://launch/legendary/Sugar");
        assert!(!hades.linux);
        let witcher = all
            .iter()
            .find(|o| o.game.app_id == "heroic-1207658924")
            .unwrap();
        assert_eq!(witcher.game.name, "The Witcher 3");
        assert!(witcher.linux);
        assert_eq!(tool(hades).as_deref(), Some("GE-Proton11-16"));
        assert_eq!(prefix(hades), Some(PathBuf::from("/prefixes/Hades")));

        assert!(!is_on(hades));
        assert!(turn_on(hades, Path::new("/home/u/.local/bin/cachyplay")).unwrap());
        assert!(is_on(hades));
        let s = heroic_settings(hades).unwrap();
        let list = s["wrapperOptions"].as_array().unwrap();
        // CachyPlay first, the player's own wrapper kept after it.
        assert_eq!(list[0]["args"], "run --app heroic-Sugar --");
        assert_eq!(list[1]["exe"], "gamemoderun");
        assert!(
            !turn_on(hades, Path::new("/x/cachyplay")).unwrap(),
            "already on"
        );
        assert!(turn_off(hades).unwrap());
        assert!(!is_on(hades));
        let s = heroic_settings(hades).unwrap();
        assert_eq!(s["wrapperOptions"].as_array().unwrap().len(), 1);
        // Heroic's other settings for the game are untouched.
        assert_eq!(s["winePrefix"], "/prefixes/Hades");

        // A game Heroic hasn't written settings for yet: asks to open them once.
        let e = turn_on(witcher, Path::new("/x/cachyplay"))
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("Open The Witcher 3's settings in Heroic once"),
            "{e}"
        );
    }

    #[test]
    fn switches_a_heroic_games_proton_and_puts_it_back() {
        let dir = tempfile::tempdir().unwrap();
        heroic_home(dir.path());
        let hades = find(dir.path(), "heroic-Sugar").unwrap();
        let t = crate::compat::Tool {
            name: "proton_experimental".into(),
            folder: "Proton - Experimental".into(),
            display: "Proton Experimental".into(),
            path: PathBuf::from("/steam/steamapps/common/Proton - Experimental"),
        };
        let prev = set_tool(&hades, &t).unwrap();
        assert_eq!(tool(&hades).as_deref(), Some("Proton - Experimental"));
        restore_tool(&hades, &prev).unwrap();
        assert_eq!(tool(&hades).as_deref(), Some("GE-Proton11-16"));
    }

    #[test]
    fn lutris_games_get_a_command_prefix_that_keeps_the_players_own() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir
            .path()
            .join(".local/share/lutris/games/hollow-knight-1712345678.yml");
        w(&f, "game:\n  exe: /games/hk/hollow_knight.exe\n  prefix: /prefixes/hk\nsystem:\n  prefix_command: gamemoderun\nwine:\n  version: wine-ge-8-26-x86_64\n");
        let o = find(dir.path(), "lutris-hollow-knight").expect("listed");
        assert_eq!(o.game.name, "Hollow Knight");
        assert_eq!(o.launch_url, "lutris:rungame/hollow-knight");
        assert!(!o.linux);
        assert_eq!(tool(&o).as_deref(), Some("wine-ge-8-26-x86_64"));
        assert!(turn_on(&o, Path::new("/b/cachyplay")).unwrap());
        let t = fs::read_to_string(&f).unwrap();
        assert_eq!(
            yml_get(&t, "system", "prefix_command").as_deref(),
            Some("/b/cachyplay run --app lutris-hollow-knight -- gamemoderun")
        );
        assert!(
            t.contains("wine:\n  version: wine-ge-8-26-x86_64"),
            "rest kept: {t}"
        );
        assert!(turn_off(&o).unwrap());
        let t = fs::read_to_string(&f).unwrap();
        assert_eq!(
            yml_get(&t, "system", "prefix_command").as_deref(),
            Some("gamemoderun")
        );

        // No system section at first: it's added, and removed again with nothing left behind.
        let g = dir.path().join(".local/share/lutris/games/celeste-1.yml");
        w(&g, "game:\n  exe: /games/celeste/Celeste\n");
        let o = find(dir.path(), "lutris-celeste").unwrap();
        assert!(o.linux);
        turn_on(&o, Path::new("/b/cachyplay")).unwrap();
        assert!(is_on(&o));
        turn_off(&o).unwrap();
        let t = fs::read_to_string(&g).unwrap();
        assert!(!t.contains("prefix_command"), "{t}");
        assert!(
            !can_switch("lutris-celeste") && can_switch("heroic-Sugar") && !can_switch("1240440")
        );
    }
}
