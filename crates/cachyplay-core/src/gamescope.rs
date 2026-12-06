// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-game display settings: Gamescope (render smaller and upscale, cap the frame rate, HDR) and
//! the upscalers Proton can add (FSR for games without their own, the newest DLSS on NVIDIA, FSR 4
//! on AMD's newest cards). Each is a switch you can see and turn off; they're used from the next
//! start, by CachyPlay's launch helper, the same way as OBS game capture.

use crate::manage::{read_json, write_json};
use crate::paths::Paths;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const TOOL: &str = "gamescope";
pub const INSTALL_COMMAND: &str = "sudo pacman -S --needed gamescope";

/// How Gamescope scales the game up to the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Upscale {
    /// AMD FidelityFX Super Resolution 1: sharp, works with any card.
    #[default]
    Fsr,
    /// NVIDIA Image Scaling.
    Nis,
    /// Whole-pixel steps, for pixel-art games.
    Integer,
    /// Plain smooth scaling.
    Linear,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    /// Start the game inside Gamescope.
    pub gamescope: bool,
    /// The screen's size (Gamescope's -W/-H). None: the size CachyPlay reads from the screen.
    pub screen_width: Option<u32>,
    pub screen_height: Option<u32>,
    /// How big the game draws, as a share of the screen: 100 (no upscaling), 77, 67, 59, 50.
    pub render_percent: u32,
    pub upscale: Upscale,
    /// Frame limit (Gamescope's -r); None for no limit.
    pub fps_limit: Option<u32>,
    pub hdr: bool,
    pub fullscreen: bool,
    /// FSR from Proton for games without an upscaler of their own (WINE_FULLSCREEN_FSR): set a
    /// lower resolution in the game, fullscreen. GE-Proton and proton-cachyos.
    pub proton_fsr: bool,
    /// Proton swaps the game's DLSS for the newest version (PROTON_DLSS_UPGRADE). NVIDIA.
    pub dlss_upgrade: bool,
    /// Proton swaps FSR 3.1 for FSR 4 (PROTON_FSR4_UPGRADE). AMD Radeon RX 9000.
    pub fsr4_upgrade: bool,
}

impl Display {
    pub fn is_default(&self) -> bool {
        !self.gamescope && !self.proton_fsr && !self.dlss_upgrade && !self.fsr4_upgrade
    }
}

fn file(paths: &Paths, app_id: &str) -> PathBuf {
    paths.config.join("display").join(format!("{app_id}.json"))
}

pub fn load(paths: &Paths, app_id: &str) -> Display {
    read_json(&file(paths, app_id)).unwrap_or_default()
}

/// Save a game's display settings; all off removes the file.
pub fn save(paths: &Paths, app_id: &str, d: &Display) -> Result<()> {
    let f = file(paths, app_id);
    if d.is_default() {
        match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => return Ok(()),
        }
    }
    if let Some(dir) = f.parent() {
        std::fs::create_dir_all(dir)?;
    }
    write_json(&f, d)
}

pub fn installed() -> bool {
    crate::sys::which(TOOL).is_some()
}

/// The size of the first connected screen, from the kernel's list of modes (the first one is its
/// own best size).
pub fn screen_size(root: &crate::pccheck::Root) -> Option<(u32, u32)> {
    let mut dirs: Vec<_> = std::fs::read_dir(root.p("/sys/class/drm"))
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().contains('-'))
        })
        .collect();
    dirs.sort();
    dirs.iter().find_map(|d| {
        let status = std::fs::read_to_string(d.join("status")).ok()?;
        if status.trim() != "connected" {
            return None;
        }
        let modes = std::fs::read_to_string(d.join("modes")).ok()?;
        let (w, h) = modes.lines().next()?.split_once('x')?;
        Some((
            w.trim().parse().ok()?,
            h.trim()
                .trim_end_matches(|c: char| !c.is_ascii_digit())
                .parse()
                .ok()?,
        ))
    })
}

/// Gamescope's options for these settings, given the screen's size.
pub fn args(d: &Display, screen: Option<(u32, u32)>) -> Vec<String> {
    let mut a = Vec::new();
    let (sw, sh) = match (d.screen_width, d.screen_height, screen) {
        (Some(w), Some(h), _) => (w, h),
        (_, _, Some(s)) => s,
        _ => (1920, 1080),
    };
    let pct = if d.render_percent == 0 {
        100
    } else {
        d.render_percent.clamp(25, 100)
    };
    let (gw, gh) = (sw * pct / 100, sh * pct / 100);
    a.extend(["-W".into(), sw.to_string(), "-H".into(), sh.to_string()]);
    a.extend(["-w".into(), gw.to_string(), "-h".into(), gh.to_string()]);
    if pct < 100 {
        match d.upscale {
            Upscale::Fsr => a.extend(["-F".into(), "fsr".into()]),
            Upscale::Nis => a.extend(["-F".into(), "nis".into()]),
            Upscale::Integer => a.extend(["-S".into(), "integer".into()]),
            Upscale::Linear => a.extend(["-F".into(), "linear".into()]),
        }
    }
    if let Some(r) = d.fps_limit.filter(|r| *r > 0) {
        a.extend(["-r".into(), r.to_string()]);
    }
    if d.hdr {
        a.push("--hdr-enabled".into());
    }
    if d.fullscreen {
        a.push("-f".into());
    }
    a
}

/// What the settings add to the game's environment: (name, value, why).
pub fn env(d: &Display) -> Vec<(String, String, String)> {
    let mut v = Vec::new();
    if d.proton_fsr {
        v.push((
            "WINE_FULLSCREEN_FSR".into(),
            "1".into(),
            "FSR upscaling from Proton".into(),
        ));
        v.push((
            "WINE_FULLSCREEN_FSR_STRENGTH".into(),
            "2".into(),
            "FSR upscaling from Proton".into(),
        ));
    }
    if d.dlss_upgrade {
        v.push((
            "PROTON_ENABLE_NVAPI".into(),
            "1".into(),
            "Newest DLSS".into(),
        ));
        v.push((
            "PROTON_DLSS_UPGRADE".into(),
            "1".into(),
            "Newest DLSS".into(),
        ));
    }
    if d.fsr4_upgrade {
        v.push(("PROTON_FSR4_UPGRADE".into(), "1".into(), "FSR 4".into()));
    }
    v
}

/// One line for the launch record and the game page: "Gamescope: 1706×960 → 2560×1440, FSR, 120 FPS".
pub fn describe(d: &Display, screen: Option<(u32, u32)>) -> Option<String> {
    if !d.gamescope {
        return None;
    }
    let a = args(d, screen);
    let num = |flag: &str| {
        a.iter()
            .position(|x| x == flag)
            .and_then(|i| a.get(i + 1))
            .cloned()
            .unwrap_or_default()
    };
    let mut s = format!("Gamescope: {}×{}", num("-w"), num("-h"));
    if num("-w") != num("-W") {
        s.push_str(&format!(
            " → {}×{}, {}",
            num("-W"),
            num("-H"),
            match d.upscale {
                Upscale::Fsr => "FSR",
                Upscale::Nis => "NIS",
                Upscale::Integer => "sharp pixels",
                Upscale::Linear => "smooth",
            }
        ));
    }
    if let Some(r) = d.fps_limit.filter(|r| *r > 0) {
        s.push_str(&format!(", {r} FPS"));
    }
    if d.hdr {
        s.push_str(", HDR");
    }
    Some(s)
}

/// For the game page.
#[derive(Debug, Clone, Serialize)]
pub struct DisplayInfo {
    pub settings: Display,
    pub gamescope_installed: bool,
    pub install_command: &'static str,
    /// The screen's size as read, so the window can show what the percentages mean.
    pub screen: Option<(u32, u32)>,
    /// What the Gamescope settings come to, in words.
    pub summary: Option<String>,
}

pub fn info(paths: &Paths, app_id: &str) -> DisplayInfo {
    let settings = load(paths, app_id);
    let screen = screen_size(&crate::pccheck::Root::system());
    DisplayInfo {
        summary: describe(&settings, screen),
        settings,
        gamescope_installed: installed(),
        install_command: INSTALL_COMMAND,
        screen,
    }
}

/// Games with Gamescope turned on.
pub fn games_using(paths: &Paths) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(paths.config.join("display"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let id = e.path().file_stem()?.to_string_lossy().into_owned();
            read_json::<Display>(&e.path())
                .filter(|d| d.gamescope)
                .map(|_| id)
        })
        .collect();
    v.sort();
    v
}

/// The PC check's item: Gamescope is on for some games but isn't installed.
pub fn check(paths: &Paths, installed: bool) -> Option<crate::pccheck::Check> {
    let using = games_using(paths);
    if using.is_empty() || installed {
        return None;
    }
    Some(crate::pccheck::Check {
        id: "gamescope_missing".into(),
        title: "Gamescope isn't installed".into(),
        level: crate::pccheck::Level::Warn,
        detail: format!(
            "It's turned on for {} {}, which start without it until it's installed.",
            using.len(),
            if using.len() == 1 { "game" } else { "games" }
        ),
        command: Some(INSTALL_COMMAND.into()),
        action: None,
    })
}

/// Already running inside Gamescope (a Steam Deck–style session, or Gamescope in the launch
/// options): starting another one inside it isn't wanted.
pub fn already_inside() -> bool {
    std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamescope_options_follow_the_settings() {
        let mut d = Display {
            gamescope: true,
            render_percent: 67,
            fps_limit: Some(120),
            hdr: true,
            ..Default::default()
        };
        let a = args(&d, Some((2560, 1440))).join(" ");
        assert_eq!(
            a,
            "-W 2560 -H 1440 -w 1715 -h 964 -F fsr -r 120 --hdr-enabled"
        );
        assert_eq!(
            describe(&d, Some((2560, 1440))).unwrap(),
            "Gamescope: 1715×964 → 2560×1440, FSR, 120 FPS, HDR"
        );
        // Full size: no upscaler; a size typed in wins over the screen's.
        d.render_percent = 100;
        d.screen_width = Some(1920);
        d.screen_height = Some(1080);
        d.upscale = Upscale::Integer;
        assert_eq!(
            args(&d, Some((2560, 1440))).join(" "),
            "-W 1920 -H 1080 -w 1920 -h 1080 -r 120 --hdr-enabled"
        );
        d.render_percent = 50;
        assert!(args(&d, None).join(" ").contains("-S integer"));
        assert_eq!(describe(&Display::default(), None), None);
    }

    #[test]
    fn upscalers_set_protons_switches() {
        let d = Display {
            proton_fsr: true,
            dlss_upgrade: true,
            fsr4_upgrade: true,
            ..Default::default()
        };
        let names: Vec<String> = env(&d).into_iter().map(|e| e.0).collect();
        assert_eq!(
            names,
            [
                "WINE_FULLSCREEN_FSR",
                "WINE_FULLSCREEN_FSR_STRENGTH",
                "PROTON_ENABLE_NVAPI",
                "PROTON_DLSS_UPGRADE",
                "PROTON_FSR4_UPGRADE"
            ]
        );
        assert!(env(&Display::default()).is_empty());
    }

    #[test]
    fn settings_are_saved_per_game_and_all_off_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(dir.path());
        let d = Display {
            gamescope: true,
            render_percent: 77,
            ..Default::default()
        };
        save(&p, "1240440", &d).unwrap();
        assert_eq!(load(&p, "1240440"), d);
        assert_eq!(load(&p, "heroic-Sugar"), Display::default());
        assert_eq!(games_using(&p), ["1240440"]);
        assert!(check(&p, false).is_some_and(|c| c.detail.contains("1 game,")));
        assert!(check(&p, true).is_none());
        save(&p, "1240440", &Display::default()).unwrap();
        assert!(!file(&p, "1240440").exists());
        assert!(check(&p, false).is_none());
    }

    #[test]
    fn reads_the_connected_screens_size() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        let w = |p: &str, s: &str| {
            let f = r.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, s).unwrap();
        };
        w("sys/class/drm/card1-HDMI-A-1/status", "disconnected\n");
        w("sys/class/drm/card1-DP-1/status", "connected\n");
        w("sys/class/drm/card1-DP-1/modes", "2560x1440\n1920x1080\n");
        assert_eq!(
            screen_size(&crate::pccheck::Root(r.to_path_buf())),
            Some((2560, 1440))
        );
    }
}
