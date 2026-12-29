// SPDX-License-Identifier: GPL-3.0-or-later
//! Fixes you applied to a game from a suggestion (one click, undo any time).
//!
//! They live in `~/.local/share/cachyplay/fixes/<appid>.json` and are applied by the launch
//! wrapper at game start, alongside the game's fix file. Nothing in Steam's files changes, so
//! applying or undoing a fix works even while Steam is open (as long as CachyPlay is on for the
//! game). Only allowed environment variables and plain game arguments are possible.

use crate::manage::{now, read_json, write_json};
use crate::paths::Paths;
use crate::recipes::env_allowed;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Fixes for how smoothly a game runs (a frame-rate cap), not for crashes: they don't start a new
/// round of crash testing or count as the crash fix being tested.
pub fn for_performance(id: &str) -> bool {
    id.starts_with("frame_cap")
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Fix {
    /// The suggestion this came from, e.g. "disable_vulkan_layers".
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub args: Vec<String>,
    pub applied_at: String,
    /// Diagnostic-only fixes (like PROTON_LOG=1) that should be removed after use.
    #[serde(default)]
    pub temporary: bool,
    /// What the player said when asked "Did it work?" (true = yes). Beats CachyPlay's own guess.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GameFixes {
    pub app_id: String,
    #[serde(default)]
    pub fixes: Vec<Fix>,
}

fn path(paths: &Paths, app_id: &str) -> PathBuf {
    paths.data.join("fixes").join(format!("{app_id}.json"))
}

pub fn load(paths: &Paths, app_id: &str) -> GameFixes {
    let mut f: GameFixes = read_json(&path(paths, app_id)).unwrap_or_else(|| GameFixes {
        app_id: app_id.into(),
        fixes: vec![],
    });
    for x in &mut f.fixes {
        if let Some(l) = plain_label(&x.id) {
            x.label = l.into();
        }
    }
    f
}

/// Names older versions saved for fixes that have a plain name now, so a start recorded before the
/// rename shows the same name as the fix does today (one fix, one name).
const OLD_LABELS: [(&str, &str); 5] = [
    ("NVIDIA raw access chains off", "nvidia_raw_access_chains"),
    ("Vulkan layers off", "disable_vulkan_layers"),
    ("Detailed Proton log (temporary)", "capture_proton_log"),
    ("Detailed Proton log", "capture_proton_log"),
    (
        "Capture the details of the next crash",
        "capture_proton_log",
    ),
];

/// Today's name for a fix as a start's record lists it ("Fix: NVIDIA raw access chains off" →
/// "Fix: New NVIDIA graphics feature off"). Anything else is returned as it is.
pub fn current_name(applied: &str) -> String {
    let (prefix, label) = match applied.strip_prefix("Fix: ") {
        Some(l) => ("Fix: ", l),
        None => ("", applied),
    };
    OLD_LABELS
        .iter()
        .find(|(old, _)| *old == label)
        .and_then(|(_, id)| plain_label(id))
        .map(|new| format!("{prefix}{new}"))
        .unwrap_or_else(|| applied.to_string())
}

/// Short names for fixes, by what they do rather than the technical name (that's in the fix's
/// details). Older saved fixes are shown with these too.
pub fn plain_label(id: &str) -> Option<&'static str> {
    match id {
        "nvidia_raw_access_chains" => Some("New NVIDIA graphics feature off"),
        SINGLE_QUEUE => Some("Direct3D 12 work in one line"),
        NVIDIA_GENERATED_COMMANDS => Some("NVIDIA generated commands off"),
        "disable_vulkan_layers" => Some("Graphics add-ons off"),
        // It's taken off as the start it's for begins: "temporary" didn't say for how long.
        "capture_proton_log" => Some("Capture crash details (next start only)"),
        _ => None,
    }
}

/// Environment variables a fix may set: the recipe allow-list, plus the loader switch for add-ons.
pub fn fix_env_allowed(k: &str) -> bool {
    env_allowed(k) || k == "VK_LOADER_LAYERS_DISABLE"
}

/// Settings that only write logs or draw numbers on the screen: never a reason a game runs well.
pub fn only_shows(k: &str) -> bool {
    k.contains("_LOG")
        || k.ends_with("DEBUG")
        || k.starts_with("MANGOHUD")
        || matches!(k, "DXVK_HUD" | "VKD3D_HUD" | "PROTON_DUMP_DEBUG_COMMANDS")
}

/// Settings worth writing into a start's record and the bug report: the ones games, Proton and
/// graphics drivers read. Steam's own settings, controller mappings (which name your devices)
/// and long values stay out.
pub fn reported_setting(k: &str) -> bool {
    let graphics = crate::recipes::env_allowed(k)
        || ["VK_", "__NV_", "__GLX_", "NVPRESENT_", "DRI_", "KWIN_"]
            .iter()
            .any(|p| k.starts_with(p));
    graphics
        && !k.starts_with("SDL_GAMECONTROLLER")
        && std::env::var(k).map_or(true, |v| v.len() <= 200)
}

/// Makes VKD3D-Proton use one queue for graphics and compute work.
pub const SINGLE_QUEUE: &str = "vkd3d_single_queue";
/// Turns off one NVIDIA feature VKD3D-Proton uses for some Direct3D 12 games.
pub const NVIDIA_GENERATED_COMMANDS: &str = "nvidia_generated_commands";
pub const NVIDIA_GENERATED_COMMANDS_SETTING: &str =
    "VKD3D_DISABLE_EXTENSIONS=VK_NV_device_generated_commands_compute";

/// The id of the "Try these settings" entry.
pub const YOUR_SETTINGS: &str = "your_settings";

/// Variables a player may not set through "Try these settings": they change how programs load or
/// where they look for things, not how a game draws.
const NEVER: &[&str] = &[
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "PATH",
    "HOME",
    "USER",
    "SHELL",
    "XDG_RUNTIME_DIR",
    "DBUS_SESSION_BUS_ADDRESS",
    "PYTHONPATH",
    "PERL5LIB",
    "STEAM_COMPAT_DATA_PATH",
    "STEAM_COMPAT_CLIENT_INSTALL_PATH",
    "WINEPREFIX",
];

pub fn your_setting_allowed(k: &str) -> bool {
    !NEVER.contains(&k)
        && !k.is_empty()
        && k.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Parse "VKD3D_CONFIG=no_upload_hvv -force-d3d12" into settings and game options.
pub fn parse_settings(text: &str) -> Result<(BTreeMap<String, String>, Vec<String>)> {
    let mut env = BTreeMap::new();
    let mut args = Vec::new();
    for tok in text.split_whitespace() {
        if tok == "%command%" {
            bail!("Leave out %command%: CachyPlay adds these for you.");
        }
        if tok.contains(['`', ';', '$', '|', '&', '<', '>', '\'', '"']) {
            bail!("{tok:?} has characters that aren't allowed here.");
        }
        match tok.split_once('=') {
            Some((k, v)) if !k.is_empty() && !k.starts_with('-') => {
                let ok_name = k
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
                    && !k.starts_with(|c: char| c.is_ascii_digit());
                if !ok_name {
                    bail!(
                        "{k:?} isn't a setting name (settings look like NAME=value, in capitals)."
                    );
                }
                if NEVER.contains(&k) {
                    bail!("{k} can't be set here.");
                }
                env.insert(k.to_string(), v.to_string());
            }
            _ => args.push(tok.to_string()),
        }
    }
    Ok((env, args))
}

/// "Try these settings": your own settings and game options for one game, applied by CachyPlay at
/// launch (Steam's launch options stay as they are). Empty text removes them.
pub fn set_your_settings(paths: &Paths, app_id: &str, text: &str) -> Result<Option<Fix>> {
    let text = text.trim();
    if text.is_empty() {
        remove(paths, app_id, YOUR_SETTINGS)?;
        return Ok(None);
    }
    let (env, args) = parse_settings(text)?;
    let fix = Fix {
        id: YOUR_SETTINGS.into(),
        label: format!("Your settings: {text}"),
        env,
        args,
        applied_at: now(),
        temporary: false,
        verdict: None,
    };
    let mut all = load(paths, app_id);
    if all
        .fixes
        .iter()
        .any(|f| f.id == YOUR_SETTINGS && f.label != fix.label)
    {
        let _ = crate::tries::record_off(paths, app_id, YOUR_SETTINGS, Some("testing"));
    }
    let _ = crate::tries::record_on(paths, app_id, YOUR_SETTINGS, &fix.label);
    all.fixes.retain(|f| f.id != YOUR_SETTINGS);
    all.fixes.push(fix.clone());
    write_json(&path(paths, app_id), &all)?;
    Ok(Some(fix))
}

pub fn apply(paths: &Paths, app_id: &str, mut fix: Fix) -> Result<()> {
    if let Some(k) = fix.env.keys().find(|k| !fix_env_allowed(k)) {
        bail!("{k} can't be set by a fix");
    }
    if fix
        .args
        .iter()
        .any(|a| a.contains(';') || a.contains('`') || a.contains('$'))
    {
        bail!("invalid game argument");
    }
    let mut all = load(paths, app_id);
    // Applying a fix that's already in place (Apply pressed again) isn't a new change: it keeps
    // the time it first went on, so History doesn't say "Turned on" while it was on all along.
    let already = all
        .fixes
        .iter()
        .find(|f| f.id == fix.id)
        .map(|f| f.applied_at.clone());
    fix.applied_at = already
        .clone()
        .filter(|a| !a.is_empty())
        .unwrap_or_else(now);
    if !fix.temporary {
        let _ = crate::tries::record_on_at(paths, app_id, &fix.id, &fix.label, &fix.applied_at);
    }
    all.fixes.retain(|f| f.id != fix.id);
    // One graphics mode at a time: a fix asking for Direct3D 12 replaces one asking for Vulkan.
    // The one replaced isn't crossed off; it just isn't in place any more.
    let modes = |f: &Fix| -> Vec<usize> {
        crate::engine::joined(&f.args)
            .iter()
            .filter_map(|a| crate::engine::graphics_mode(a))
            .collect()
    };
    let wanted = modes(&fix);
    if !wanted.is_empty() {
        let replaced: Vec<String> = all
            .fixes
            .iter()
            .filter(|f| f.id != YOUR_SETTINGS && modes(f).iter().any(|m| !wanted.contains(m)))
            .map(|f| f.id.clone())
            .collect();
        for id in &replaced {
            let _ = crate::tries::record_off(paths, app_id, id, None);
        }
        all.fixes.retain(|f| !replaced.contains(&f.id));
    }
    all.fixes.push(fix);
    write_json(&path(paths, app_id), &all)
}

pub fn remove(paths: &Paths, app_id: &str, id: &str) -> Result<bool> {
    let mut all = load(paths, app_id);
    // A fix put on by an older version may have no record of going on: add it now (with the time
    // it went on), so taking it off always leaves a line in History.
    if let Some(f) = all.fixes.iter().find(|f| f.id == id && !f.temporary) {
        let applied = crate::clock::wall(&f.applied_at);
        let tries = crate::tries::load(paths, app_id);
        let covered = tries
            .tries
            .iter()
            .rev()
            .find(|t| t.id == id)
            .is_some_and(|t| {
                // Still open, or closed since this fix went on (its removal is already recorded).
                t.off_at.is_none() || applied.is_none_or(|a| t.off().is_some_and(|o| o >= a))
            });
        if !covered {
            let _ = crate::tries::record_on_at(paths, app_id, id, &f.label, &f.applied_at);
        }
    }
    let _ = crate::tries::record_off(paths, app_id, id, None);
    let before = all.fixes.len();
    all.fixes.retain(|f| f.id != id);
    if all.fixes.is_empty() {
        let _ = fs::remove_file(path(paths, app_id));
    } else {
        write_json(&path(paths, app_id), &all)?;
    }
    Ok(all.fixes.len() != before)
}

/// Record the player's answer to "Did it work?" for an applied fix.
pub fn set_verdict(paths: &Paths, app_id: &str, id: &str, worked: bool) -> Result<()> {
    let mut all = load(paths, app_id);
    let Some(f) = all.fixes.iter_mut().find(|f| f.id == id) else {
        bail!("that fix isn't applied to this game");
    };
    f.verdict = Some(worked);
    write_json(&path(paths, app_id), &all)
}

/// Every game that has fixes applied.
pub fn games_with_fixes(paths: &Paths) -> Vec<String> {
    fs::read_dir(paths.data.join("fixes"))
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    e.file_name()
                        .to_string_lossy()
                        .strip_suffix(".json")
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {

    #[test]
    fn one_graphics_mode_at_a_time() {
        let dir = std::env::temp_dir().join(format!("cp-modes-{}", std::process::id()));
        let paths = Paths::isolated(&dir);
        let fix = |id: &str, arg: &str| Fix {
            id: id.into(),
            label: id.into(),
            env: BTreeMap::new(),
            args: vec![arg.into()],
            applied_at: String::new(),
            temporary: false,
            verdict: None,
        };
        apply(&paths, "7", fix("shader_cache", "-nosplash")).unwrap();
        apply(&paths, "7", fix("unity_vulkan", "-force-vulkan")).unwrap();
        apply(&paths, "7", fix("unity_d3d12", "-force-d3d12")).unwrap();
        let ids: Vec<String> = load(&paths, "7").fixes.into_iter().map(|f| f.id).collect();
        // Direct3D 12 replaced Vulkan; the unrelated fix stays.
        assert_eq!(ids, ["shader_cache", "unity_d3d12"]);
        // Replaced, not crossed off.
        assert!(crate::tries::load(&paths, "7")
            .ruled_out("unity_vulkan")
            .is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn saved_fixes_get_their_plain_names() {
        let dir = std::env::temp_dir().join(format!("cp-plain-{}", std::process::id()));
        let paths = Paths::isolated(&dir);
        let file = path(&paths, "7");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            r#"{"app_id":"7","fixes":[{"id":"nvidia_raw_access_chains","label":"NVIDIA raw access chains off","env":{},"args":[],"applied_at":"2026-11-25T21:31:04-08:00"}]}"#,
        )
        .unwrap();
        assert_eq!(
            load(&paths, "7").fixes[0].label,
            "New NVIDIA graphics feature off"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn your_settings_are_parsed_and_checked() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        let f = set_your_settings(&p, "1240440", "VKD3D_CONFIG=no_upload_hvv  -force-d3d12")
            .unwrap()
            .unwrap();
        assert_eq!(f.env["VKD3D_CONFIG"], "no_upload_hvv");
        assert_eq!(f.args, vec!["-force-d3d12"]);
        assert_eq!(
            f.label,
            "Your settings: VKD3D_CONFIG=no_upload_hvv  -force-d3d12"
        );
        assert_eq!(load(&p, "1240440").fixes.len(), 1);
        for bad in [
            "LD_PRELOAD=/tmp/x.so",
            "game-performance %command%",
            "X=$(rm)",
            "lower=1",
            "A=1;B",
        ] {
            assert!(set_your_settings(&p, "1240440", bad).is_err(), "{bad}");
        }
        assert!(set_your_settings(&p, "1240440", "  ").unwrap().is_none());
        assert!(load(&p, "1240440").fixes.is_empty());
    }

    use super::*;

    #[test]
    fn one_fix_has_one_name_in_old_and_new_records() {
        assert_eq!(
            current_name("Fix: NVIDIA raw access chains off"),
            "Fix: New NVIDIA graphics feature off"
        );
        assert_eq!(
            current_name("Fix: New NVIDIA graphics feature off"),
            "Fix: New NVIDIA graphics feature off"
        );
        assert_eq!(
            current_name("Use the graphics card"),
            "Use the graphics card"
        );
    }

    #[test]
    fn applying_a_fix_again_keeps_when_it_went_on() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        let f = Fix {
            id: "x".into(),
            label: "X".into(),
            ..Default::default()
        };
        apply(&p, "1", f.clone()).unwrap();
        let first = load(&p, "1").fixes[0].applied_at.clone();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        apply(&p, "1", f).unwrap();
        assert_eq!(load(&p, "1").fixes[0].applied_at, first);
        assert_eq!(crate::tries::load(&p, "1").tries.len(), 1);
    }

    fn fix(id: &str, env: &[(&str, &str)]) -> Fix {
        Fix {
            id: id.into(),
            label: id.into(),
            env: env
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            args: vec![],
            applied_at: String::new(),
            temporary: false,
            verdict: None,
        }
    }

    #[test]
    fn apply_replace_and_remove() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        apply(
            &p,
            "1",
            fix("layers", &[("VK_LOADER_LAYERS_DISABLE", "VK_LAYER_AFMF")]),
        )
        .unwrap();
        apply(
            &p,
            "1",
            fix(
                "layers",
                &[(
                    "VK_LOADER_LAYERS_DISABLE",
                    "VK_LAYER_AFMF,VK_LAYER_MAKO_render",
                )],
            ),
        )
        .unwrap();
        let f = load(&p, "1");
        assert_eq!(f.fixes.len(), 1, "same id replaces");
        assert_eq!(
            f.fixes[0].env["VK_LOADER_LAYERS_DISABLE"],
            "VK_LAYER_AFMF,VK_LAYER_MAKO_render"
        );
        assert_eq!(games_with_fixes(&p), vec!["1"]);
        assert!(remove(&p, "1", "layers").unwrap());
        assert!(load(&p, "1").fixes.is_empty());
        assert!(games_with_fixes(&p).is_empty());
    }

    #[test]
    fn refuses_unsafe_values() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::isolated(d.path());
        assert!(apply(&p, "1", fix("x", &[("LD_PRELOAD", "/tmp/evil.so")])).is_err());
        let mut f = fix("y", &[]);
        f.args = vec!["-a; rm -rf ~".into()];
        assert!(apply(&p, "1", f).is_err());
    }

    #[test]
    fn settings_that_only_log_or_show_arent_fixes() {
        for k in [
            "PROTON_LOG",
            "PROTON_LOG_DIR",
            "DXVK_LOG_LEVEL",
            "VKD3D_DEBUG",
            "WINEDEBUG",
            "DXVK_HUD",
            "MANGOHUD",
        ] {
            assert!(only_shows(k), "{k}");
        }
        for k in [
            "PROTON_NO_ESYNC",
            "DXVK_FRAME_RATE",
            "VKD3D_CONFIG",
            "PROTON_ENABLE_WAYLAND",
        ] {
            assert!(!only_shows(k), "{k}");
        }
    }
}
