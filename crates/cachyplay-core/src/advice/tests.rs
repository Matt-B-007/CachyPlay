// SPDX-License-Identifier: GPL-3.0-or-later
#[test]
fn every_applied_change_is_listed_with_undo() {
    let f = crate::testutil::FakeSteam::new();
    let ctx = f.ctx();
    let g = ctx.steam.find_game("1240440").unwrap();
    crate::fixes::apply(
        &ctx.paths,
        "1240440",
        fix(
            "unity_d3d12",
            "Start in Direct3D 12",
            &[],
            &["-force-d3d12"],
            false,
        ),
    )
    .unwrap();
    crate::fixes::set_your_settings(&ctx.paths, "1240440", "VKD3D_CONFIG=no_upload_hvv").unwrap();
    let ins = insights(&ctx, &g);
    let ids: Vec<&str> = ins.applied.iter().map(|a| a.id.as_str()).collect();
    assert!(
        ids.contains(&"unity_d3d12") && ids.contains(&"your_settings"),
        "{ids:?}"
    );
    // Both went on since the last start: stacking another should be warned about.
    assert_eq!(
        ins.changed_since_start.len(),
        2,
        "{:?}",
        ins.changed_since_start
    );
    // Undoing because it made things worse keeps it crossed off.
    crate::tries::record_off(&ctx.paths, "1240440", "unity_d3d12", Some("worse")).unwrap();
    crate::fixes::remove(&ctx.paths, "1240440", "unity_d3d12").unwrap();
    let ins = insights(&ctx, &g);
    assert!(!ins.applied.iter().any(|a| a.id == "unity_d3d12"));
    assert!(
        ins.find_cause
            .ruled_out
            .iter()
            .any(|r| r.contains("Direct3D 12")),
        "{:?}",
        ins.find_cause.ruled_out
    );
}

#[test]
fn a_forced_mode_that_breaks_the_game_stays_visible_and_ruled_out() {
    // SHRED A BILLION, Nov 25: "Start in Direct3D 12" gave a black screen. The game's log then
    // said Direct3D 12, so the suggestion (and its Undo) used to disappear.
    let log = "Initialize engine version: 6000.0.74f1\nForcing GfxDevice: Direct3D 12\nKernel 'MainUploadScatterInstances' not found\n";
    let mut ev = Evidence {
        app_id: "5472080".into(),
        game_name: "SHRED A BILLION".into(),
        uses_proton: true,
        unity: Some(crate::insights::unity_info(log, "SHRED A BILLION")),
        ..Default::default()
    };
    ev.fixes.fixes.push(fix(
        "unity_d3d12",
        "Start in Direct3D 12",
        &[],
        &["-force-d3d12"],
        false,
    ));
    let out = suggest(&ev);
    let d3d12 = out
        .iter()
        .find(|s| s.id == "unity_d3d12")
        .expect("still listed while it's on");
    assert_eq!(d3d12.status, Status::DidntHelp);
    assert!(
        d3d12.why[0].contains("MainUploadScatterInstances"),
        "{:?}",
        d3d12.why
    );
    // After Undo, the try is remembered: still listed, still ruled out, with "Try again".
    ev.fixes.fixes.clear();
    ev.unity = Some(crate::insights::unity_info(
        "Version:  Direct3D 11.0 [level 11.1]\n",
        "SHRED A BILLION",
    ));
    ev.tries.tries.push(crate::tries::Try {
        id: "unity_d3d12".into(),
        label: "Try the game's Direct3D 12 mode".into(),
        on_at: "2026-11-25T21:07:07-08:00".into(),
        off_at: Some("2026-11-25T21:30:00-08:00".into()),
        off_reason: None,
        ruled_out: Some("Black screen: the game doesn't include Direct3D 12.".into()),
    });
    let out = suggest(&ev);
    let d3d12 = out.iter().find(|s| s.id == "unity_d3d12").unwrap();
    assert_eq!(d3d12.status, Status::DidntHelp);
    assert!(d3d12.try_again);
    assert!(
        d3d12.why[0].starts_with("Ruled out for this game (Nov 25): Black screen"),
        "{:?}",
        d3d12.why
    );
}

use super::*;
use crate::crashmatch::{at, parse_kernel_faults, parse_steam_sessions};

/// Every file under `dir`, with its size, change time and contents: to show nothing was written.
fn snapshot(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let Ok(m) = std::fs::symlink_metadata(&p) else {
                continue;
            };
            if m.is_dir() {
                todo.push(p);
            } else {
                let bytes = std::fs::read(&p).unwrap_or_default();
                out.push((p, bytes, m.modified().unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// A game set to CachyPlay in Steam, with GE-Proton installed, never started.
fn set_to_cachyplay(f: &crate::testutil::FakeSteam) {
    let root = f.steam_root();
    let ge = root.join("compatibilitytools.d/GE-Proton11-12");
    std::fs::create_dir_all(&ge).unwrap();
    std::fs::write(
        ge.join("compatibilitytool.vdf"),
        "\"compatibilitytools\"\n{\n \"compat_tools\"\n {\n  \"GE-Proton11-12\"\n  {\n   \"install_path\" \".\"\n   \"display_name\" \"GE-Proton11-12\"\n  }\n }\n}\n",
    )
    .unwrap();
    crate::compattool::install(&root, std::path::Path::new("/usr/bin/true")).unwrap();
    std::fs::create_dir_all(root.join("config")).unwrap();
    std::fs::write(
        root.join("config/config.vdf"),
        "\"InstallConfigStore\"\n{\n \"Software\"\n {\n  \"Valve\"\n  {\n   \"Steam\"\n   {\n    \"CompatToolMapping\"\n    {\n     \"1240440\"\n     {\n      \"name\" \"cachyplay\"\n     }\n    }\n   }\n  }\n }\n}\n",
    )
    .unwrap();
}

#[test]
fn opening_a_game_page_writes_nothing() {
    let f = crate::testutil::FakeSteam::new();
    set_to_cachyplay(&f);
    let ctx = f.ctx();
    assert!(crate::compat::via_cachyplay(&ctx, "1240440"));
    let g = ctx.steam.find_game("1240440").unwrap();
    crate::fixes::apply(
        &ctx.paths,
        "1240440",
        fix(
            "unity_d3d12",
            "Start in Direct3D 12",
            &[],
            &["-force-d3d12"],
            false,
        ),
    )
    .unwrap();
    let before = snapshot(f.home());
    let ins = insights(&ctx, &g);
    let _ = for_game(&ctx, &g);
    // The page still shows the Proton it suggests (GE-Proton set up here, or a Proton installed for
    // the whole PC, such as CachyOS's proton-cachyos in /usr/share/steam/compatibilitytools.d)…
    let picked = ins
        .proton_pick
        .as_ref()
        .map(|p| p.tool.clone())
        .expect("a Proton is suggested");
    // …but reading it changed no file anywhere under home.
    let after = snapshot(f.home());
    let names = |s: &[(std::path::PathBuf, Vec<u8>, std::time::SystemTime)]| {
        s.iter().map(|x| x.0.clone()).collect::<Vec<_>>()
    };
    assert_eq!(names(&before), names(&after), "files appeared or went");
    for (b, a) in before.iter().zip(&after) {
        assert!(b == a, "{} changed", a.0.display());
    }
    assert!(crate::compattool::first_pick(&ctx.paths, "1240440").is_none());
    // A change (here: settling after a start) is where the first pick is kept.
    settle(&ctx, &g);
    assert_eq!(
        crate::compattool::first_pick(&ctx.paths, "1240440"),
        Some(picked)
    );
}

#[test]
fn the_first_start_only_works_out_the_proton() {
    let f = crate::testutil::FakeSteam::new();
    set_to_cachyplay(&f);
    let ctx = f.ctx();
    let g = ctx.steam.find_game("1240440").unwrap();
    // Being tested (a fix is on), so a Proton is suggested.
    crate::fixes::apply(
        &ctx.paths,
        "1240440",
        fix(
            "unity_d3d12",
            "Start in Direct3D 12",
            &[],
            &["-force-d3d12"],
            false,
        ),
    )
    .unwrap();
    let before = snapshot(f.home());
    settle_first_pick(&ctx, &g);
    let picked = crate::compattool::first_pick(&ctx.paths, "1240440");
    assert!(picked.is_some());
    assert_eq!(picked, insights(&ctx, &g).proton_pick.map(|p| p.tool));
    // Only the first pick was written; the rest waits for settle after the game closes.
    let after = snapshot(f.home());
    let changed: Vec<_> = after
        .iter()
        .filter(|a| !before.iter().any(|b| b == *a))
        .map(|a| a.0.clone())
        .collect();
    assert_eq!(changed.len(), 1, "{changed:?}");
    assert!(
        crate::fsutil::read_capped(&changed[0], 200, 200)
            .is_some_and(|t| t.contains(picked.as_deref().unwrap())),
        "{changed:?}"
    );
    // Kept: a second call leaves it alone.
    settle_first_pick(&ctx, &g);
    assert_eq!(crate::compattool::first_pick(&ctx.paths, "1240440"), picked);
}

#[test]
fn a_fix_on_when_the_game_crashed_is_listed_to_rule_out() {
    // The SHRED A BILLION case: Direct3D 12 forced, the log shows it can't work.
    let log = "Initialize engine version: 6000.0.74f1\nForcing GfxDevice: Direct3D 12\nKernel 'MainUploadScatterInstances' not found\n";
    let mut ev = Evidence {
        app_id: "5472080".into(),
        game_name: "SHRED A BILLION".into(),
        uses_proton: true,
        unity: Some(crate::insights::unity_info(log, "SHRED A BILLION")),
        ..Default::default()
    };
    ev.fixes.fixes.push(fix(
        "unity_d3d12",
        "Start in Direct3D 12",
        &[],
        &["-force-d3d12"],
        false,
    ));
    let out = suggest(&ev);
    let failed = super::insights::failed_fixes(&ev, &out);
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert_eq!(failed[0].0, "unity_d3d12");
}

const LOG: &str = include_str!("../../tests/fixtures/kernel-warnings-short.log");
const CONSOLE: &str = "[2026-11-23 12:09:58] Game process added : AppID 5335510 \"x\", ProcID 1\n\
[2026-11-23 12:12:40] Game process removed: AppID 5335510 \"x\", ProcID 1\n\
[2026-11-23 18:25:10] Game process added : AppID 5335510 \"x\", ProcID 2\n\
[2026-11-23 18:27:30] Game process removed: AppID 5335510 \"x\", ProcID 2\n\
[2026-11-23 18:33:59] Game process added : AppID 5335510 \"x\", ProcID 3\n\
[2026-11-23 18:36:00] Game process removed: AppID 5335510 \"x\", ProcID 3\n\
[2026-11-23 18:37:15] Game process added : AppID 1240440 \"x\", ProcID 4\n";

fn layer(name: &str, desc: &str, active: bool, trusted: bool) -> Layer {
    Layer {
        name: name.into(),
        description: desc.into(),
        manifest: String::new(),
        active,
        trusted,
    }
}

fn matt(log: &str) -> Evidence {
    let now = at(2026, 11, 23, 18, 45, 0);
    let events = crashmatch::crash_events(
        &parse_kernel_faults(log, now),
        &parse_steam_sessions(CONSOLE),
        now,
    );
    Evidence {
        app_id: "5335510".into(),
        game_name: "Moon Sweepers".into(),
        // The time this evidence is read at, so the test means the same on any day.
        now: Some(now),
        game_updated: Some(at(2026, 11, 21, 9, 0, 0)),
        events,
        names: [
            ("5335510".to_string(), "Moon Sweepers".to_string()),
            ("1240440".to_string(), "Halo Infinite".to_string()),
        ]
        .into(),
        layers: vec![
            layer(
                "VK_LAYER_AFMF",
                "AMD Fluid Motion Frames style frame generation for Linux",
                true,
                false,
            ),
            layer(
                "VK_LAYER_MAKO_render",
                "MAKO Renderer graphics layer",
                true,
                false,
            ),
            layer(
                "VK_LAYER_MANGOHUD_overlay_x86_64",
                "Vulkan Hud Overlay",
                false,
                false,
            ),
            layer(
                "VK_LAYER_VALVE_steam_overlay_64",
                "Steam Overlay Layer",
                true,
                true,
            ),
        ],
        driver_updates: vec![DriverUpdate {
            at: at(2026, 11, 20, 10, 0, 0),
            package: "nvidia-utils".into(),
            from: "620.60.01-1".into(),
            to: "620.73.04-1".into(),
        }],
        uses_proton: true,
        is_unity: true,
        ..Default::default()
    }
}

#[test]
fn matts_case_recommends_turning_off_mako_and_afmf_first() {
    let s = suggest(&matt(LOG));
    let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(ids[0], "disable_vulkan_layers", "{ids:?}");
    assert_eq!(ids[1], "driver_rollback");
    assert!(ids.contains(&"gpu_stock_clocks") && ids.contains(&"capture_proton_log"));
    assert!(
        !ids.contains(&"game_specific"),
        "several games crash, so it's not game-specific"
    );
    let top = &s[0];
    let env = &top.fix.as_ref().unwrap().env;
    assert_eq!(
        env["VK_LOADER_LAYERS_DISABLE"], "VK_LAYER_AFMF,VK_LAYER_MAKO_render",
        "only always-on third-party layers"
    );
    assert!(
        top.why[0].contains("2 different programs: Halo Infinite, Moon Sweepers"),
        "{:?}",
        top.why
    );
    assert!(s[1]
        .why
        .iter()
        .any(|w| w.contains("620.60.01-1 to 620.73.04-1")));
}

#[test]
fn single_game_case_points_at_the_game() {
    let only_moon: String = LOG
        .lines()
        .filter(|l| !l.contains("00 MAIN"))
        .collect::<Vec<_>>()
        .join("\n");
    let s = suggest(&matt(&only_moon));
    let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect();
    assert!(
        ids.contains(&"game_specific") && !ids.contains(&"driver_rollback"),
        "{ids:?}"
    );
    let g = s.iter().find(|x| x.id == "game_specific").unwrap();
    assert!(
        g.why.iter().any(|w| w.contains("updated on Nov 21")),
        "{:?}",
        g.why
    );
}

#[test]
fn no_crashes_no_noise() {
    let mut ev = matt("");
    ev.events.clear();
    assert!(suggest(&ev).is_empty());
}

#[test]
fn tracks_whether_a_fix_worked() {
    let mut ev = matt(LOG);
    ev.fixes.fixes.push(Fix {
        id: "disable_vulkan_layers".into(),
        label: "x".into(),
        env: Default::default(),
        args: vec![],
        applied_at: "2026-11-23T18:50:00-08:00".into(),
        temporary: false,
        verdict: None,
    });
    assert_eq!(suggest(&ev)[0].status, Status::Applied);
    let rec = |t: &str, failed| LaunchRecord {
        app_id: "5335510".into(),
        started_at: t.into(),
        runtime_secs: 3600.0,
        exit_code: Some(0),
        signal: None,
        failed,
        passthrough: false,
        applied: vec![],
        skipped: vec![],
        prep_error: None,
        running: false,
        ..Default::default()
    };
    // A launch that's still going says nothing yet, and nobody is asked.
    ev.launches = vec![LaunchRecord {
        running: true,
        ..rec("2026-11-23T18:55:00-08:00", false)
    }];
    assert_eq!(suggest(&ev)[0].status, Status::Applied);
    assert!(!suggest(&ev)[0].ask_verdict);
    ev.launches = vec![rec("2026-11-23T18:55:00-08:00", false)];
    assert_eq!(suggest(&ev)[0].status, Status::Worked);
    assert!(
        suggest(&ev)[0].ask_verdict,
        "played since: ask if it worked"
    );
    // The player's answer beats the guess.
    ev.fixes.fixes[0].verdict = Some(false);
    assert_eq!(suggest(&ev)[0].status, Status::DidntHelp);
    assert!(!suggest(&ev)[0].ask_verdict);
    ev.fixes.fixes[0].verdict = None;
    // Closing early without a crash proves nothing: the player may have closed it.
    ev.launches.push(rec("2026-11-23T20:00:00-08:00", true));
    assert_eq!(suggest(&ev)[0].status, Status::Worked);
    // Undone after it made things worse: stays ruled out for this game.
    let saved = ev.fixes.clone();
    ev.fixes.fixes.clear();
    ev.tries.tries.push(crate::tries::Try {
        id: saved.fixes[0].id.clone(),
        label: saved.fixes[0].label.clone(),
        on_at: "2026-11-23T18:00:00-08:00".into(),
        off_at: Some("2026-11-23T20:10:00-08:00".into()),
        off_reason: Some("worse".into()),
        ruled_out: Some("You undid it because it made things worse.".into()),
    });
    assert_eq!(
        suggest(&ev)
            .iter()
            .find(|x| x.id == saved.fixes[0].id)
            .unwrap()
            .status,
        Status::DidntHelp
    );
    ev.tries.tries.clear();
    ev.fixes = saved;
    // Ran on the built-in chip last time: say so near the top.
    ev.launches.push(LaunchRecord {
        gpu: Some("the built-in AMD graphics chip".into()),
        gpu_integrated: Some(true),
        ..rec("2026-11-23T21:00:00-08:00", false)
    });
    let s = suggest(&ev);
    let b = s
        .iter()
        .find(|x| x.id == "builtin_gpu")
        .expect("builtin_gpu suggestion");
    assert!(b.why[0].contains("built-in AMD graphics chip"));
    // On the card the next time: the suggestion goes away.
    ev.launches.push(LaunchRecord {
        gpu: Some("the NVIDIA graphics card".into()),
        gpu_integrated: Some(false),
        ..rec("2026-11-23T22:00:00-08:00", false)
    });
    assert!(suggest(&ev).iter().all(|x| x.id != "builtin_gpu"));
}

/// The Nov 24 report: Moon Sweepers worked on Nov 15, the game updated Nov 18, it has failed
/// every start since Nov 22 with three Proton versions, the driver changed Nov 23, and
/// Cyberpunk ran for 5 hours on the new driver.
fn matt_nov24() -> Evidence {
    let exp = "~/.local/share/Steam/steamapps/common/Proton - Experimental";
    let ge12 = "~/.local/share/Steam/compatibilitytools.d/GE-Proton11-12-x86_64";
    let cachy = "/usr/share/steam/compatibilitytools.d/proton-cachyos-slr";
    let ge11 = "~/.local/share/Steam/compatibilitytools.d/GE-Proton11-11-x86_64";
    let line = |t: &str, kind: &str, app: &str, tool: &str| {
        format!("[{t}] Game process {kind} : AppID {app} \"reaper SteamLaunch AppId={app} -- '{tool}'/proton waitforexitandrun  'x.exe'\", ProcID 1\n")
    };
    let mut log = String::new();
    for (a, b, app, tool) in [
        ("2026-11-15 08:38:19", "2026-11-15 11:01:54", "5335510", exp),
        ("2026-11-22 09:42:45", "2026-11-22 09:44:45", "5335510", exp),
        (
            "2026-11-22 09:46:08",
            "2026-11-22 09:47:16",
            "5335510",
            ge12,
        ),
        (
            "2026-11-22 09:50:35",
            "2026-11-22 09:50:48",
            "5335510",
            cachy,
        ),
        ("2026-11-23 12:11:17", "2026-11-23 12:12:17", "5335510", exp),
        ("2026-11-23 18:26:35", "2026-11-23 18:27:12", "5335510", exp),
        (
            "2026-11-23 18:36:34",
            "2026-11-23 18:40:34",
            "1240440",
            ge11,
        ),
        (
            "2026-11-24 07:30:33",
            "2026-11-24 12:49:27",
            "1091500",
            ge12,
        ),
        ("2026-11-24 13:51:51", "2026-11-24 13:52:40", "5335510", exp),
    ] {
        log += &line(a, "added", app, tool);
        log += &line(b, "removed", app, tool);
    }
    let sessions = parse_steam_sessions(&log);
    let kernel = "2026-11-23T12:11:26-08:00 h kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=4874, name=Unity Main Thre, channel 0xa
2026-11-23T18:26:44-08:00 h kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=224093, name=Unity Main Thre, channel 0x10
2026-11-23T18:40:28-08:00 h kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=236921, name=00 MAIN, channel 0x10
2026-11-24T13:52:01-08:00 h kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=395739, name=Unity Main Thre, channel 0x1e";
    let now = at(2026, 11, 24, 13, 53, 0);
    let events = crashmatch::crash_events(&parse_kernel_faults(kernel, now), &sessions, now);
    let tool = |name: &str, folder: &str, display: &str| crate::compat::Tool {
        name: name.into(),
        folder: folder.into(),
        display: display.into(),
        ..Default::default()
    };
    Evidence {
        app_id: "5335510".into(),
        game_name: "Moon Sweepers".into(),
        // The time this evidence is read at, so the test means the same on any day.
        now: Some(now),
        game_updated: Some(at(2026, 11, 18, 18, 47, 5)),
        events,
        names: [
            ("5335510".to_string(), "Moon Sweepers".to_string()),
            ("1240440".to_string(), "Halo Infinite".to_string()),
            ("1091500".to_string(), "Cyberpunk 2077".to_string()),
        ]
        .into(),
        driver_updates: vec![DriverUpdate {
            at: at(2026, 11, 23, 12, 7, 7),
            package: "linux-cachyos-nvidia-open".into(),
            from: "7.3.5-2".into(),
            to: "7.3.6-1".into(),
        }],
        uses_proton: true,
        is_unity: true,
        has_proton_log: true,
        sessions,
        tools: vec![
            tool(
                "proton_experimental",
                "Proton - Experimental",
                "Proton Experimental",
            ),
            tool("GE-Proton11-11", "GE-Proton11-11-x86_64", "GE-Proton11-11"),
            tool("GE-Proton11-12", "GE-Proton11-12-x86_64", "GE-Proton11-12"),
            tool(
                "proton-cachyos-slr",
                "proton-cachyos-slr",
                "proton-cachyos (SLR)",
            ),
        ],
        ..Default::default()
    }
}

/// Halo Infinite, Nov 25–27 (Matt's beta.17 report): seven crashes on proton-cachyos-slr,
/// then CachyPlay "switched" the game to that same Proton.
fn halo_nov27(switched: bool) -> Evidence {
    let cachy = "/usr/share/steam/compatibilitytools.d/proton-cachyos-slr";
    let ge11 = "~/.local/share/Steam/compatibilitytools.d/GE-Proton11-11-x86_64";
    let line = |t: &str, kind: &str, tool: &str| {
        format!("[{t}] Game process {kind} : AppID 1240440 \"reaper SteamLaunch AppId=1240440 -- '{tool}'/proton waitforexitandrun  'x.exe'\", ProcID 1\n")
    };
    let mut log = String::new();
    for (a, b, tool) in [
        ("2026-11-23 18:28:28", "2026-11-23 18:32:28", ge11),
        ("2026-11-24 13:55:36", "2026-11-24 14:00:36", ge11),
        ("2026-11-25 16:48:43", "2026-11-25 16:53:50", ge11),
        ("2026-11-25 16:55:43", "2026-11-25 16:59:25", cachy),
        ("2026-11-25 17:04:59", "2026-11-25 17:08:25", cachy),
        ("2026-11-25 17:13:27", "2026-11-25 17:16:25", cachy),
        ("2026-11-25 17:20:10", "2026-11-25 17:29:33", cachy),
        ("2026-11-25 19:20:06", "2026-11-25 19:26:51", cachy),
        ("2026-11-25 19:36:05", "2026-11-25 19:41:59", cachy),
    ] {
        log += &line(a, "added", tool);
        log += &line(b, "removed", tool);
    }
    let sessions = parse_steam_sessions(&log);
    let kernel: String = ["2026-11-25T16:53:47", "2026-11-25T16:59:21", "2026-11-25T17:08:21", "2026-11-25T17:16:21", "2026-11-25T17:29:29", "2026-11-25T19:26:47", "2026-11-25T19:41:55"]
        .iter()
        .map(|t| format!("{t}-08:00 h kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=1, name=HaloInfinite.ex, channel 0x10\n"))
        .collect();
    let now = at(2026, 11, 27, 8, 7, 0);
    let events = crashmatch::crash_events(&parse_kernel_faults(&kernel, now), &sessions, now);
    let tool = |name: &str, folder: &str, display: &str| crate::compat::Tool {
        name: name.into(),
        folder: folder.into(),
        display: display.into(),
        ..Default::default()
    };
    Evidence {
        app_id: "1240440".into(),
        game_name: "Halo Infinite".into(),
        events,
        sessions,
        tools: vec![
            tool(
                "proton_experimental",
                "Proton - Experimental",
                "Proton Experimental",
            ),
            tool("GE-Proton11-11", "GE-Proton11-11-x86_64", "GE-Proton11-11"),
            tool(
                "proton-cachyos-slr",
                "proton-cachyos-slr",
                "proton-cachyos-11.0-20261015 (steam linux runtime)",
            ),
        ],
        forced_tool: Some("proton-cachyos-slr".into()),
        uses_proton: true,
        switched_tool: switched.then(|| "proton-cachyos-slr".into()),
        switched_at: switched.then(|| at(2026, 11, 26, 9, 0, 0)),
        now: Some(now),
        ..Default::default()
    }
}

#[test]
fn driver_history_is_judged_from_the_first_crash() {
    let up = |at: DateTime, p: &str, from: &str, to: &str| crate::evidence::DriverUpdate {
        at,
        package: p.into(),
        from: from.into(),
        to: to.into(),
    };
    let mut ev = halo_nov27(false);
    ev.driver_updates = vec![
        up(
            at(2026, 11, 20, 6, 20, 38),
            "nvidia-utils",
            "620.70.06-2",
            "620.73.04-1",
        ),
        up(
            at(2026, 11, 21, 5, 54, 46),
            "nvidia-settings",
            "620.70.06-1",
            "620.73.04-1",
        ),
        up(
            at(2026, 11, 25, 7, 48, 49),
            "linux-cachyos-nvidia-open",
            "7.3.6-1",
            "7.3.6-2",
        ),
        up(
            at(2026, 11, 26, 13, 14, 25),
            "linux-cachyos-nvidia-open",
            "7.3.6-2",
            "7.3.6-3",
        ),
    ];
    let c = driver_context(&ev).unwrap();
    assert_eq!(
        c.closest.unwrap().to,
        "7.3.6-2",
        "the update just before the first crash, not the Nov 26 one"
    );
    assert_eq!(
        c.version_change.unwrap().package,
        "nvidia-utils",
        "nvidia-settings isn't the driver"
    );
    assert_eq!(
        c.ran_after.len(),
        2,
        "Nov 23 and Nov 24 ran without crashing"
    );
    let note = ran_after_note(&c).unwrap();
    assert!(note.contains("too short to clear it"), "{note}");
    assert_eq!(c.after.len(), 1);
    let line = crate::report::driver_timeline(&ev).unwrap();
    assert!(
        line.contains("9 hours after linux-cachyos-nvidia-open 7.3.6-1 → 7.3.6-2"),
        "{line}"
    );
    assert!(
        line.contains("last changed on Nov 20 (nvidia-utils"),
        "{line}"
    );
    assert!(
        !line.contains("nvidia-settings") && !line.contains("7.3.6-3"),
        "{line}"
    );
    assert!(is_driver_package("lib32-nvidia-utils") && !is_driver_package("opencl-nvidia"));
    assert!(
        !is_driver_package("linux-cachyos") && is_driver_package("linux-cachyos-lts-nvidia-open")
    );
}

#[test]
fn never_offers_or_counts_a_switch_to_the_proton_it_crashed_on() {
    // Not switched yet: proton-cachyos-slr (6 crashes) is never the suggestion.
    let s = suggest(&halo_nov27(false));
    if let Some(c) = s.iter().find(|x| x.id == "compat_tool") {
        let t = c.switch_tool.as_ref().map(|t| t.name.as_str());
        assert_ne!(t, Some("proton-cachyos-slr"), "{}", c.title);
        assert_ne!(t, Some("GE-Proton11-11"), "{}", c.title);
    }
    // Switched to it anyway: it's crossed off at once, with the reason.
    let s = suggest(&halo_nov27(true));
    let c = s.iter().find(|x| x.id == "compat_tool").unwrap();
    assert_eq!(c.status, Status::DidntHelp, "{c:?}");
    assert!(
        c.why
            .join(" ")
            .contains("already crashed on this Proton 6 times"),
        "{:?}",
        c.why
    );
    // Names for the same build match: folder, internal name and the -x86_64 form.
    assert!(same_tool("GE-Proton11-11-x86_64", "GE-Proton11-11"));
    assert!(same_tool("proton-cachyos-slr", "proton-cachyos-slr"));
    assert!(!same_tool("proton-cachyos", "proton-cachyos-slr"));
}

/// The same crashes in a game other players have said nothing about.
fn in_another_game(mut ev: Evidence) -> Evidence {
    for s in ev.sessions.iter_mut().filter(|s| s.app_id == "1240440") {
        s.app_id = "999".into();
    }
    for e in &mut ev.events {
        if e.app_id.as_deref() == Some("1240440") {
            e.app_id = Some("999".into());
        }
    }
    ev.app_id = "999".into();
    ev
}

fn valve(version: &str) -> crate::compat::Tool {
    let folder = format!("Proton {version}");
    crate::compat::Tool {
        name: crate::compat::canonical(&folder),
        display: format!("{folder}-4"),
        folder,
        ..Default::default()
    }
}

/// A start on `tool` that ran for `mins`, with a driver crash at its end when `crashed`.
fn played(ev: &mut Evidence, start: DateTime, mins: i64, tool: &str, crashed: bool) {
    let end = start + crate::clock::mins(mins);
    ev.sessions.push(crashmatch::Session {
        app_id: ev.app_id.clone(),
        start,
        end: Some(end),
        source: "Steam",
        through: String::new(),
        tool: Some(tool.into()),
        settings: vec![],
        args: vec![],
    });
    if crashed {
        let at = end - crate::clock::secs(5);
        ev.events.push(CrashEvent {
            at,
            app_id: Some(ev.app_id.clone()),
            faults: vec![crashmatch::GpuFault {
                at,
                xid: Some(109),
                ..Default::default()
            }],
        });
    }
}

fn compat_of(ev: &Evidence) -> Option<Suggestion> {
    suggest(ev).into_iter().find(|x| x.id == "compat_tool")
}

/// Halo: other NVIDIA players say newer Protons are worse, so an older generation goes before a
/// newer GE-Proton, installed or not. Once it runs well there, nothing more is suggested.
#[test]
fn halo_tries_proton_10_before_a_newer_ge_and_then_stays_on_it() {
    // Everything as on Nov 27, on Proton 10.0 instead of the last tool, with this tool set.
    let setup = |valve_10: bool| {
        let mut ev = halo_nov27(false);
        ev.now = Some(at(2026, 11, 27, 8, 7, 0));
        ev.tools.push(crate::compat::Tool {
            name: "GE-Proton11-19".into(),
            folder: "GE-Proton11-19".into(),
            display: "GE-Proton11-19".into(),
            ..Default::default()
        });
        if valve_10 {
            ev.tools.push(valve("10.0"));
        }
        ev
    };
    let ev = setup(false);
    let c = compat_of(&ev).unwrap();
    assert_eq!(
        c.title,
        "Try Valve's Proton 10.0 (a different Proton generation)"
    );
    assert!(c.switch_tool.is_none());
    assert!(c.steps[0].contains("tick Tools"), "{:?}", c.steps);
    let why = c.why.join(" ");
    assert!(
        why.contains("4 reports from NVIDIA players, Jun 23, 2026 to Sep 14, 2026"),
        "{why}"
    );
    let all = suggest(&ev);
    assert_eq!(all[0].id, "compat_tool");
    // NVIDIA's setting is offered after it, marked unsure.
    let pos = |id: &str| all.iter().position(|x| x.id == id);
    let setting = &all[pos("nvidia_generated_commands").expect("offered")];
    assert_eq!(setting.confidence, Confidence::Unsure);
    assert!(pos("nvidia_generated_commands") > pos("compat_tool"));
    // Installed: one click.
    let c = compat_of(&setup(true)).unwrap();
    assert_eq!(
        c.switch_tool.as_ref().map(|t| t.name.as_str()),
        Some("proton_10")
    );
    // One round of 17 minutes on it without a crash, CachyPlay off: it stays there.
    let start = at(2026, 11, 26, 20, 0, 0);
    let mut ev = setup(true);
    played(&mut ev, start, 17, "Proton 10.0", false);
    assert!(compat_of(&ev).is_none());
    // It crashed there too: the game's own result beats other players' reports.
    let mut ev = setup(true);
    played(&mut ev, start, 5, "Proton 10.0", true);
    let c = compat_of(&ev).unwrap();
    assert!(!c.title.contains("Proton 10.0"), "{}", c.title);
}

#[test]
fn after_crashes_on_an_older_ge_a_newer_installed_ge_comes_first() {
    // The Nov 27 Halo crashes (on GE-Proton11-11 and proton-cachyos) in another game, with
    // GE-Proton11-19 since installed: trying it is the first suggestion.
    let mut ev = in_another_game(halo_nov27(false));
    ev.tools.push(crate::compat::Tool {
        name: "GE-Proton11-19".into(),
        folder: "GE-Proton11-19".into(),
        display: "GE-Proton11-19".into(),
        ..Default::default()
    });
    let s = suggest(&ev);
    let c = s.iter().find(|x| x.id == "compat_tool").unwrap();
    assert_eq!(
        c.switch_tool.as_ref().map(|t| t.name.as_str()),
        Some("GE-Proton11-19")
    );
    assert_eq!(
        c.title,
        "Try GE-Proton11-19 (newer than the GE-Proton it crashed on)"
    );
    assert!(
        c.why
            .join(" ")
            .contains("newer than GE-Proton11-11, which it crashed on"),
        "{:?}",
        c.why
    );
    assert_eq!(
        s[0].id,
        "compat_tool",
        "{:?}",
        s.iter().map(|x| &x.id).collect::<Vec<_>>()
    );
    // Once a second version of the same generation has failed, a newer one from it isn't offered
    // any more.
    played(
        &mut ev,
        at(2026, 11, 26, 20, 0, 0),
        4,
        "GE-Proton11-16",
        true,
    );
    let c = compat_of(&ev).unwrap();
    assert!(c.title.contains("Proton 10.0"), "{}", c.title);
    assert!(
        c.why
            .join(" ")
            .contains("2 versions of Proton 11 (GE-Proton11-11 and GE-Proton11-16)"),
        "{:?}",
        c.why
    );
    // Without a newer GE installed, the order is as before: no GE-Proton is put first.
    let s = suggest(&in_another_game(halo_nov27(false)));
    if let Some(c) = s.iter().find(|x| x.id == "compat_tool") {
        assert!(!c.title.contains("newer than the GE-Proton"), "{}", c.title);
        assert_ne!(c.priority, 2);
    }
}

#[test]
fn nov24_points_at_the_game_update_not_the_driver() {
    let s = suggest(&matt_nov24());
    let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect();
    assert_eq!(ids[0], "game_update", "{ids:?}");
    let top = &s[0];
    assert_eq!(top.title, "This started with the game's Nov 18 update");
    let why = top.why.join(" | ");
    assert!(why.contains("ran normally on Nov 15 (2 h 23 min)"), "{why}");
    assert!(
        why.contains("Since Nov 22, all 6 starts failed (3 starts with a GPU driver crash)"),
        "{why}"
    );
    assert!(
        why.contains("Cyberpunk 2077 ran 5 h 18 min on Nov 24"),
        "{why}"
    );

    let driver = s.iter().find(|x| x.id == "driver_rollback").unwrap();
    assert_eq!(driver.priority, 50);
    let dwhy = driver.why.join(" | ");
    assert!(
        dwhy.contains("same driver")
            && dwhy.contains("started failing on Nov 22, before this update"),
        "{dwhy}"
    );

    let compat = s.iter().find(|x| x.id == "compat_tool").unwrap();
    assert_eq!(compat.title, "Try GE-Proton11-11 for this game");
    assert_eq!(compat.switch_tool.as_ref().unwrap().name, "GE-Proton11-11");
    let cwhy = compat.why.join(" | ");
    assert!(cwhy.contains("Proton Experimental (4 of 4 starts), GE-Proton11-12 (1 of 1 starts), proton-cachyos (SLR) (1 of 1 starts)"), "{cwhy}");
    assert!(
        cwhy.contains("last worked with Proton Experimental on Nov 15")
            && cwhy.contains("3 different versions"),
        "{cwhy}"
    );
    assert!(compat.priority > driver.priority, "a long shot comes late");
}

/// The real Nov 24 crash with everything CachyPlay now reads: the Unity log (Direct3D 11,
/// forced; its own FSR frame generation) and how the games that run fine are set up.
#[test]
fn nov24_full_picture_regression() {
    let mut ev = matt_nov24();
    ev.unity = Some(crate::insights::UnityInfo {
        graphics: Some("Direct3D 11".into()),
        forced: true,
        frame_generation: true,
        version: Some("1.0.6".into()),
        ..Default::default()
    });
    ev.working = vec![crate::insights::WorkingGame {
        app_id: "1091500".into(),
        name: "Cyberpunk 2077".into(),
        minutes: 318,
        tool: Some("GE-Proton11-12-x86_64".into()),
        launch_options: "obs-gamecapture %command%".into(),
    }];
    let s = suggest(&ev);
    let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect();
    // The cause first, then the things to try in the game, then long shots.
    assert_eq!(ids[0], "game_update", "{ids:?}");
    assert_eq!(s[0].confidence, Confidence::Likely);
    let pos = |id: &str| {
        ids.iter()
            .position(|x| *x == id)
            .unwrap_or_else(|| panic!("{id} missing: {ids:?}"))
    };
    assert!(pos("game_frame_generation") < pos("unity_d3d12"));
    assert!(pos("unity_d3d12") < pos("unity_vulkan"));
    assert!(pos("unity_vulkan") < pos("driver_rollback"));
    let d3d12 = &s[pos("unity_d3d12")];
    assert_eq!(d3d12.fix.as_ref().unwrap().args, vec!["-force-d3d12"]);
    assert!(d3d12.why.join(" ").contains("Cyberpunk 2077"));
    // Never confidently blame the driver other games run fine on.
    assert_eq!(s[pos("driver_rollback")].confidence, Confidence::Unsure);
    // Cyberpunk only adds a wrapper, no NAME=value settings: nothing to copy.
    assert!(!ids.iter().any(|i| i.starts_with("copy_")));
    // No anti-cheat in this game.
    assert!(!ids.contains(&"anti_cheat"));
}

#[test]
fn nov24_summary_is_three_plain_lines() {
    let mut ev = matt_nov24();
    ev.unity = Some(crate::insights::UnityInfo {
        graphics: Some("Direct3D 11".into()),
        forced: true,
        frame_generation: true,
        version: None,
        ..Default::default()
    });
    let s = suggest(&ev);
    let sum = summary(&ev, &s);
    assert_eq!(sum.light, Light::Red);
    assert!(
        sum.what
            .starts_with("Every start since Nov 22 failed (6 starts: 3 crashed, 3 closed early)"),
        "{}",
        sum.what
    );
    assert_eq!(
        sum.why.as_deref(),
        Some("Likely: this started with the game's Nov 18 update.")
    );
    assert!(
        sum.todo
            .as_deref()
            .unwrap()
            .starts_with("Check the game's news"),
        "{:?}",
        sum.todo
    );
    assert_eq!(sum.fix_id.as_deref(), Some("unity_d3d12"));
}

#[test]
fn developer_report_is_short_and_specific() {
    let mut ev = matt_nov24();
    ev.unity = Some(crate::insights::UnityInfo {
        graphics: Some("Direct3D 11".into()),
        forced: true,
        frame_generation: true,
        version: Some("1.0.6".into()),
        ..Default::default()
    });
    let t =
        crate::outreach::developer_report(&ev, Some("620.73.04"), Some("NVIDIA GeForce RTX 5090"));
    assert!(t.starts_with("Moon Sweepers 1.0.6 crashes on Linux"), "{t}");
    assert!(
        t.contains("Every start since Nov 22 fails (6 starts"),
        "{t}"
    );
    assert!(t.contains("NVIDIA Xid 109"), "{t}");
    assert!(
        t.contains("Direct3D 11 (forced by the game); the game's frame generation is on"),
        "{t}"
    );
    assert!(
        t.contains("NVIDIA GeForce RTX 5090, driver 620.73.04"),
        "{t}"
    );
    assert!(t.lines().count() <= 10);
    let s = suggest(&ev);
    let url = crate::outreach::share_fix_url(
        &ev,
        s.iter().find(|x| x.fix.is_some()).unwrap(),
        None,
        None,
    );
    assert!(url.starts_with("https://github.com/Matt-B-007/CachyPlay/issues/new?labels=fix-worked&title=Fix%20worked"), "{url}");
}

#[test]
fn summary_waits_for_an_applied_fix_before_offering_another() {
    let mut ev = matt_nov24();
    ev.unity = Some(crate::insights::UnityInfo {
        graphics: Some("Direct3D 11".into()),
        forced: true,
        frame_generation: false,
        version: None,
        ..Default::default()
    });
    ev.fixes.fixes.push(fix(
        "unity_d3d12",
        "Start in Direct3D 12",
        &[],
        &["-force-d3d12"],
        false,
    ));
    ev.fixes.fixes[0].applied_at = "2026-11-24T23:00:00-08:00".into();
    let sum = summary(&ev, &suggest(&ev));
    assert_eq!(sum.light, Light::Yellow);
    assert!(
        sum.what.starts_with("Testing a fix: Start in Direct3D 12"),
        "{}",
        sum.what
    );
    assert_eq!(
        sum.fix_id, None,
        "no stacking fixes while one is being tried"
    );
    // Once the player says it didn't help, the next fix is offered.
    ev.fixes.fixes[0].verdict = Some(false);
    let sum = summary(&ev, &suggest(&ev));
    assert_eq!(sum.light, Light::Red);
    assert!(sum.fix_id.is_some());
}

#[test]
fn copies_settings_from_a_game_that_works() {
    let mut ev = matt_nov24();
    ev.working = vec![crate::insights::WorkingGame {
        app_id: "1240440".into(),
        name: "Halo Infinite".into(),
        minutes: 120,
        tool: Some("GE-Proton11-11-x86_64".into()),
        launch_options: "PROTON_ENABLE_NVAPI=1 SOMETHING_ELSE=1 %command%".into(),
    }];
    let s = suggest(&ev);
    let c = s.iter().find(|x| x.id == "copy_1240440").unwrap();
    let f = c.fix.as_ref().unwrap();
    // Only settings CachyPlay allows in fixes are copied.
    assert_eq!(
        f.env.get("PROTON_ENABLE_NVAPI").map(String::as_str),
        Some("1")
    );
    assert!(!f.env.contains_key("SOMETHING_ELSE"));
    assert_eq!(c.confidence, Confidence::Unsure);
}

#[test]
fn warns_first_about_anti_cheat_that_blocks_linux() {
    let mut ev = matt_nov24();
    ev.anti_cheat = Some(crate::insights::AntiCheat {
        kind: "BattlEye".into(),
        blocks_linux: true,
    });
    let s = suggest(&ev);
    assert_eq!(s[0].id, "anti_cheat");
    assert_eq!(s[0].confidence, Confidence::Likely);
}

#[test]
fn says_so_when_every_proton_failed() {
    let mut ev = matt_nov24();
    ev.tools.retain(|t| t.name != "GE-Proton11-11");
    let s = suggest(&ev);
    let compat = s.iter().find(|x| x.id == "compat_tool").unwrap();
    assert_eq!(compat.title, "Changing the Proton version won't fix this");
    assert_eq!(compat.status, Status::DidntHelp);
    assert!(compat.switch_tool.is_none());
}

#[test]
fn spots_launch_options_in_the_wrong_order() {
    assert_eq!(
        misplaced_launch_options("PROTON_ENABLE_NVAPI=1"),
        Some((
            vec!["PROTON_ENABLE_NVAPI=1".into()],
            "PROTON_ENABLE_NVAPI=1 %command%".into()
        ))
    );
    assert_eq!(
        misplaced_launch_options("%command% -nosplash DXVK_HUD=1"),
        Some((
            vec!["DXVK_HUD=1".into()],
            "DXVK_HUD=1 %command% -nosplash".into()
        ))
    );
    assert_eq!(
        misplaced_launch_options("-force-d3d11 obs-gamecapture %command%"),
        Some((
            vec!["-force-d3d11".into()],
            "obs-gamecapture %command% -force-d3d11".into()
        ))
    );
    assert_eq!(
        misplaced_launch_options("PROTON_LOG=1 gamemoderun %command% -dx11"),
        None
    );
    assert_eq!(misplaced_launch_options("-nosplash"), None);
    assert_eq!(misplaced_launch_options(""), None);
    let mut ev = matt_nov24();
    ev.user_options = "PROTON_ENABLE_NVAPI=1".into();
    let s = suggest(&ev);
    let f = s.iter().find(|x| x.id == "launch_options_order").unwrap();
    assert!(
        f.steps[1].ends_with("PROTON_ENABLE_NVAPI=1 %command%"),
        "{:?}",
        f.steps
    );
}

/// SHRED A BILLION, Nov 28: crashed with Xid 109 at 8–9 s; later every start had -dx12 in Steam.
fn shred_nov28() -> Evidence {
    let log = "Initialize engine version: 6000.0.74f1\nDirect3D:\n    Version:  Direct3D 11.0 [level 11.1]\n";
    let t = |s: &str| crate::clock::parse(s, "%Y-%m-%d %H:%M:%S").unwrap();
    let mut ev = Evidence {
        app_id: "5472080".into(),
        game_name: "SHRED A BILLION".into(),
        uses_proton: true,
        unity: Some(crate::insights::unity_info(log, "SHRED A BILLION")),
        user_options: "%command% -dx12".into(),
        now: Some(t("2026-11-28 17:00:00")),
        ..Default::default()
    };
    let session = |at: &str, secs: i64, tool: &str, args: &[&str]| crashmatch::Session {
        app_id: "5472080".into(),
        start: t(at),
        end: Some(t(at) + crate::clock::secs(secs)),
        source: "Steam",
        through: String::new(),
        tool: Some(tool.into()),
        settings: vec![],
        args: args.iter().map(|a| a.to_string()).collect(),
    };
    ev.sessions = vec![
        session("2026-11-25 21:04:10", 8, "proton_experimental", &[]),
        session("2026-11-25 21:06:03", 9, "proton-cachyos-slr", &[]),
        session("2026-11-25 21:10:01", 58, "GE-Proton11-11-x86_64", &[]),
        session(
            "2026-11-25 21:32:03",
            180,
            "GE-Proton11-11-x86_64",
            &["-dx12"],
        ),
        session(
            "2026-11-26 08:10:21",
            17_762,
            "GE-Proton11-11-x86_64",
            &["-dx12"],
        ),
    ];
    for at in ["2026-11-25 21:04:18", "2026-11-25 21:06:12"] {
        ev.events.push(CrashEvent {
            at: t(at),
            app_id: Some("5472080".into()),
            faults: vec![crate::crashmatch::GpuFault {
                at: t(at),
                xid: Some(109),
                ..Default::default()
            }],
        });
    }
    ev.launches = vec![LaunchRecord {
        app_id: "5472080".into(),
        started_at: "2026-11-25T21:10:01-08:00".into(),
        runtime_secs: 58.0,
        applied: vec!["Fix: Start in Direct3D 12".into()],
        ..Default::default()
    }];
    ev.switched_tool = Some("GE-Proton11-11-x86_64".into());
    ev.switched_at = Some(t("2026-11-25 21:09:39"));
    ev
}

#[test]
fn a_fix_already_in_steam_is_shown_as_there() {
    let out = suggest(&shred_nov28());
    let d3d12 = out
        .iter()
        .find(|s| s.id == "unity_d3d12")
        .expect("D3D12 card");
    assert!(d3d12.in_steam, "{d3d12:?}");
    assert_eq!(d3d12.status, Status::Worked);
    assert!(
        d3d12.why[0].contains("It's in your Steam launch options (-dx12)"),
        "{:?}",
        d3d12.why
    );
}

#[test]
fn a_proton_switch_played_on_for_hours_is_not_untried() {
    let out = suggest(&shred_nov28());
    let p = out
        .iter()
        .find(|s| s.id == "compat_tool")
        .expect("Proton card");
    assert_eq!(p.status, Status::Worked, "{p:?}");
}

#[test]
fn earlier_tries_through_cachyplay_are_mentioned() {
    let mut ev = shred_nov28();
    ev.user_options = "%command%".into();
    // Without the five-hour run: with nothing added, that alone means nothing needs adding.
    ev.sessions.pop();
    for s in ev.sessions.iter_mut() {
        s.args.clear();
    }
    let out = suggest(&ev);
    let d3d12 = out
        .iter()
        .find(|s| s.id == "unity_d3d12")
        .expect("D3D12 card");
    assert!(
        d3d12.why.iter().any(
            |w| w.starts_with("Tried through CachyPlay before (Nov 25): 1 start, none crashed")
        ),
        "{:?}",
        d3d12.why
    );
}

#[test]
fn direct3d_12_goes_first_when_similar_games_were_fixed_by_it() {
    let mut ev = shred_nov28();
    ev.user_options = "%command%".into();
    // Without the five-hour run: with nothing added, that alone means nothing needs adding.
    ev.sessions.pop();
    for s in ev.sessions.iter_mut() {
        s.args.clear();
    }
    ev.worked_elsewhere = vec![
        (
            "Moon Sweepers".into(),
            "unity_d3d12".into(),
            "also Unity 6000".into(),
        ),
        (
            "Another Unity game".into(),
            "unity_d3d12".into(),
            "also Unity 6000".into(),
        ),
    ];
    let out = suggest(&ev);
    assert_eq!(
        out[0].id,
        "unity_d3d12",
        "{:?}",
        out.iter().map(|s| &s.id).collect::<Vec<_>>()
    );
    assert_eq!(out[0].confidence, Confidence::Likely);
}

#[test]
fn a_game_that_never_crashed_gets_no_crash_advice_only_a_heads_up() {
    // Halo: Campaign Evolved, Nov 28: one clean 34-minute start; other games crashed.
    let mut ev = shred_nov28();
    ev.app_id = "2806050".into();
    ev.game_name = "New Unity game".into();
    ev.user_options = String::new();
    ev.launches.clear();
    ev.switched_tool = None;
    ev.switched_at = None;
    for e in ev.events.iter_mut() {
        e.app_id = Some("5472080".into());
    }
    ev.sessions = vec![crashmatch::Session {
        app_id: "2806050".into(),
        start: at(2026, 11, 28, 17, 3, 1),
        end: Some(at(2026, 11, 28, 17, 37, 0)),
        source: "Steam",
        through: String::new(),
        tool: Some("proton_experimental".into()),
        settings: vec![],
        args: vec![],
    }];
    assert!(suggest(&ev).is_empty(), "{:?}", suggest(&ev));
    ev.worked_elsewhere = vec![(
        "SHRED A BILLION".into(),
        "unity_d3d12".into(),
        "also Unity 6000".into(),
    )];
    let out = suggest(&ev);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].heads_up && out[0].title.starts_with("Heads-up"));
    assert!(out[0].why[0].starts_with("SHRED A BILLION is on this PC"));
}

#[test]
fn the_engine_tag_names_the_engine_and_its_version() {
    use crate::engine::Engine;
    let unity = |v: &str| crate::insights::UnityInfo {
        engine: Some(v.into()),
        ..Default::default()
    };
    let tag = |e, files: Option<&str>, u: Option<&crate::insights::UnityInfo>| {
        super::insights::engine_tag(e, files.map(str::to_string), u)
    };
    assert_eq!(
        tag(Engine::Unity, None, Some(&unity("6000.0.74f1")))
            .unwrap()
            .version
            .as_deref(),
        Some("6")
    );
    assert_eq!(
        tag(Engine::Unity, None, Some(&unity("6000.1.2f1")))
            .unwrap()
            .version
            .as_deref(),
        Some("6.1")
    );
    assert_eq!(
        tag(Engine::Unity, None, Some(&unity("2022.3.10f1")))
            .unwrap()
            .version
            .as_deref(),
        Some("2022.3")
    );
    let godot = tag(Engine::Godot, Some("4.3"), None).unwrap();
    assert_eq!(
        (godot.name.as_str(), godot.version.as_deref()),
        ("Godot", Some("4.3"))
    );
    assert!(godot.about.contains("--rendering-driver vulkan"));
    let mcc = tag(Engine::Blam, None, None).unwrap();
    assert!(mcc.about.contains("Unreal") && mcc.about.contains("every spelling"));
    assert!(tag(Engine::Unknown, None, None).is_none());
}

/// A display error (Xid 56, often a monitor waking) isn't a program crashing, and a program the
/// log doesn't name isn't called `a program named ""` (bug report Dec 2).
#[test]
fn display_errors_and_nameless_programs_in_the_crash_list() {
    use crate::crashmatch::{CrashEvent, GpuFault};
    let when = |s: &str| crate::clock::parse(s, "%Y-%m-%d %H:%M:%S").unwrap();
    let ev_at = |s: &str, xid: u32, process: Option<&str>| CrashEvent {
        at: when(s),
        app_id: None,
        faults: vec![GpuFault {
            at: when(s),
            xid: Some(xid),
            process: process.map(str::to_string),
            ..Default::default()
        }],
    };
    let ev = Evidence {
        app_id: "1".into(),
        events: vec![
            ev_at("2026-11-29 07:33:11", 56, None),
            ev_at("2026-12-02 18:38:47", 69, Some("plasmashell")),
            ev_at("2026-12-02 19:00:00", 31, Some("")),
        ],
        ..Default::default()
    };
    assert_eq!(
        ev.crashed_programs(),
        vec![
            "a program named \"plasmashell\"".to_string(),
            "a program the log doesn't name".to_string()
        ]
    );
}

/// Halo, Dec 5: crashed on proton-cachyos, GE-Proton11-11 and GE-Proton11-16, with the LTS kernel
/// installed and the game set to CachyPlay in Steam.
fn halo_dec5() -> Evidence {
    let mut ev = halo_nov27(false);
    let tool = |name: &str| crate::compat::Tool {
        name: name.into(),
        folder: format!("{name}-x86_64"),
        display: name.into(),
        ..Default::default()
    };
    for n in ["GE-Proton11-14", "GE-Proton11-15", "GE-Proton11-16"] {
        ev.tools.push(tool(n));
    }
    let start = at(2026, 11, 26, 20, 0, 0);
    ev.sessions.push(crashmatch::Session {
        app_id: "1240440".into(),
        start,
        end: Some(start + crate::clock::mins(3)),
        source: "Steam",
        through: String::new(),
        tool: Some("GE-Proton11-16-x86_64".into()),
        settings: vec![],
        args: vec![],
    });
    ev.events.push(CrashEvent {
        at: start + crate::clock::mins(3) - crate::clock::secs(5),
        app_id: Some("1240440".into()),
        faults: vec![crashmatch::GpuFault {
            at: start + crate::clock::mins(3) - crate::clock::secs(5),
            xid: Some(109),
            ..Default::default()
        }],
    });
    ev.forced_tool = None;
    ev
}

#[test]
fn after_several_protons_crash_it_points_below_proton() {
    let mut ev = halo_dec5();
    // Three versions, all Proton 11: a different generation comes before looking further.
    let first = compat_of(&ev).unwrap();
    assert!(first.title.contains("Proton 10.0"), "{}", first.title);
    assert!(!first.why.join(" ").contains("isn't the cause"));
    // Proton 10 and 9 crashed as well: now Proton probably isn't it.
    let on = |h| at(2026, 11, 26, h, 0, 0);
    played(&mut ev, on(21), 4, "Proton 10.0", true);
    played(&mut ev, on(22), 4, "Proton 9.0", true);
    let s = suggest(&ev);
    let compat = s.iter().find(|x| x.id == "compat_tool").unwrap();
    // A build between two that crashed (11-14, 11-15) comes after one that's different.
    assert_eq!(
        compat.switch_tool.as_ref().map(|t| t.name.as_str()),
        Some("proton_experimental"),
        "{}",
        compat.title
    );
    assert!(
        compat
            .why
            .join(" ")
            .contains("5 different versions, from more than one Proton generation, crashed"),
        "{:?}",
        compat.why
    );
    // No LTS kernel installed: no kernel suggestion.
    assert!(!s.iter().any(|x| x.id == "other_kernel"));
    ev.other_kernels = vec![crate::kernels::OtherKernel {
        package: "linux-cachyos-lts".into(),
        release: "6.18.66-2-cachyos-lts".into(),
    }];
    let s = suggest(&ev);
    let ids: Vec<&str> = s.iter().map(|x| x.id.as_str()).collect();
    let k = ids
        .iter()
        .position(|i| *i == "other_kernel")
        .expect("kernel test offered");
    let p = ids.iter().position(|i| *i == "compat_tool").unwrap();
    assert!(
        k < p,
        "the kernel test comes before another Proton: {ids:?}"
    );
    assert!(s[k].title.contains("linux-cachyos-lts"));
    // The same driver loads on both kernels: say so, since it limits what the test shows.
    ev.nvidia_driver = Some("580.105.08".into());
    let k = suggest(&ev)
        .into_iter()
        .find(|x| x.id == "other_kernel")
        .unwrap();
    assert!(
        k.why.join(" ").contains("same NVIDIA driver (580.105.08)"),
        "{:?}",
        k.why
    );
}

#[test]
fn rtx_50_cards_hanging_with_xid_109_hear_it_is_a_known_driver_bug() {
    let mut ev = halo_dec5();
    assert!(
        !suggest(&ev).iter().any(|x| x.id == "blackwell_xid109"),
        "unknown card: no claim"
    );
    ev.gpu_model = Some("NVIDIA GeForce RTX 4090".into());
    assert!(!suggest(&ev).iter().any(|x| x.id == "blackwell_xid109"));
    ev.gpu_model = Some("NVIDIA GeForce RTX 5090".into());
    let b = suggest(&ev)
        .into_iter()
        .find(|x| x.id == "blackwell_xid109")
        .expect("offered");
    assert!(
        b.steps[0].contains("fewer or slower screens"),
        "{:?}",
        b.steps
    );
    assert!(b.steps[1].contains("nvidia-bug-report.sh"));
    // It says when it was checked, against which drivers, and when that's old.
    ev.nvidia_driver = Some("620.85.02".into());
    let checked = |ev: &Evidence| {
        let all = suggest(ev);
        let b = all.iter().find(|x| x.id == "blackwell_xid109").unwrap();
        b.why.last().cloned().unwrap()
    };
    ev.now = Some(at(2026, 12, 28, 0, 0, 0));
    let now = checked(&ev);
    assert!(now.starts_with("Checked Dec 27, 2026. Players"), "{now}");
    assert!(now.ends_with("Yours is 620.85.02, one of those."), "{now}");
    ev.now = Some(at(2027, 6, 28, 0, 0, 0));
    assert!(checked(&ev).contains("6 months ago"));
}

#[test]
fn games_on_the_cachyplay_tool_switch_with_steam_open() {
    let mut ev = halo_dec5();
    ev.tools.push(valve("10.0"));
    ev.on_compat_tool = true;
    let c = suggest(&ev)
        .into_iter()
        .find(|x| x.id == "compat_tool")
        .unwrap();
    assert!(
        c.steps[0].starts_with("Press Switch below"),
        "{:?}",
        c.steps
    );
    assert!(!c.steps.join(" ").contains("Properties"), "{:?}", c.steps);
    // Not on it: Steam's own way, Apply now, and how to stop needing restarts.
    ev.on_compat_tool = false;
    let c = suggest(&ev)
        .into_iter()
        .find(|x| x.id == "compat_tool")
        .unwrap();
    let all = c.steps.join(" ");
    assert!(
        all.contains("Properties") && all.contains("Apply now"),
        "{all}"
    );
    assert!(all.contains("Settings › Compatibility tool"), "{all}");
    assert!(!all.contains("close Steam first"), "{all}");
}

#[test]
fn easy_anti_cheat_isnt_offered_for_gpu_hangs() {
    let mut ev = halo_dec5();
    ev.anti_cheat = Some(crate::insights::AntiCheat {
        kind: "Easy Anti-Cheat".into(),
        blocks_linux: false,
    });
    assert!(!suggest(&ev).iter().any(|x| x.id == "anti_cheat"));
}

#[test]
fn a_crash_after_the_switch_isnt_called_one_from_before_it() {
    // GE-Proton11-15, Dec 5: never run before the switch; the one crash came after it.
    let mut ev = halo_dec5();
    ev.switched_tool = Some("GE-Proton11-16".into());
    ev.switched_at = Some(at(2026, 11, 26, 19, 59, 0));
    let c = suggest(&ev)
        .into_iter()
        .find(|x| x.id == "compat_tool")
        .unwrap();
    assert!(
        !c.why.join(" ").contains("before the switch"),
        "{:?}",
        c.why
    );
    assert_eq!(
        c.status,
        Status::DidntHelp,
        "it crashed after the switch: didn't help"
    );
}

#[test]
fn a_game_running_its_linux_version_gets_no_proton_advice() {
    let mut ev = halo_dec5();
    assert!(suggest(&ev).iter().any(|x| x.id == "compat_tool"));
    ev.native_linux = Some("the game's Linux version, in Steam Linux Runtime 1.0 (scout)".into());
    let ids: Vec<String> = suggest(&ev).into_iter().map(|x| x.id).collect();
    for proton_only in [
        "compat_tool",
        "proton_missing",
        "capture_proton_log",
        "nvidia_raw_access_chains",
        "unity_d3d12",
    ] {
        assert!(
            !ids.iter().any(|i| i == proton_only),
            "{proton_only} in {ids:?}"
        );
    }
    // Advice about the driver and the card still applies.
    assert!(ids.iter().any(|i| i == "report_nvidia"), "{ids:?}");
}

/// The hang isn't only an RTX 50 problem: other NVIDIA cards get their own advice, after the
/// Proton suggestion, and the last resort comes after that.
#[test]
fn other_nvidia_cards_hear_about_the_same_hang() {
    let mut ev = halo_nov27(false);
    ev.now = Some(at(2026, 12, 27, 12, 0, 0));
    ev.gpu_model = Some("NVIDIA GeForce RTX 3060".into());
    ev.nvidia_driver = Some("620.85.02".into());
    let all = suggest(&ev);
    let pos = |id: &str| all.iter().position(|x| x.id == id);
    let known = &all[pos("nvidia_xid109").expect("offered")];
    assert!(
        known.why.join(" ").contains("one of those"),
        "{:?}",
        known.why
    );
    assert!(pos("blackwell_xid109").is_none());
    assert!(pos("compat_tool") < pos("nvidia_xid109"));
    let last = pos("vkd3d_single_queue").expect("offered");
    assert_eq!(all[last].confidence, Confidence::Unsure);
    assert!(Some(last) > pos("nvidia_generated_commands"));
}

/// A driver update, another Proton and a setting the player changed, all between two starts.
#[test]
fn says_when_too_many_things_changed_at_once() {
    let mut ev = in_another_game(halo_nov27(false));
    ev.now = Some(at(2026, 11, 27, 8, 7, 0));
    let from = at(2026, 11, 25, 19, 36, 5);
    ev.driver_updates = ["nvidia-utils", "lib32-nvidia-utils", "nvidia-settings"]
        .iter()
        .map(|p| crate::evidence::DriverUpdate {
            at: at(2026, 11, 26, 10, 0, 0),
            package: p.to_string(),
            from: "615.71.09-1".into(),
            to: "620.85.02-1".into(),
        })
        .collect();
    let one = crate::progress::changed_between(&ev, from, None);
    assert_eq!(
        one,
        ["NVIDIA driver 615.71.09-1 → 620.85.02-1"],
        "one driver, one change"
    );
    ev.notes.in_game = [
        ("2026-11-20T10:00:00", "async on"),
        ("2026-11-26T11:00:00", "async off"),
    ]
    .iter()
    .map(|(a, t)| crate::notes::InGame {
        at: a.to_string(),
        text: t.to_string(),
    })
    .collect();
    played(
        &mut ev,
        at(2026, 11, 26, 20, 0, 0),
        40,
        "Proton 10.0",
        false,
    );
    let next = at(2026, 11, 26, 20, 0, 0);
    let all = crate::progress::changed_between(&ev, from, Some(next));
    assert_eq!(all.len(), 3, "{all:?}");
    assert!(all.contains(&"proton-cachyos-slr → Proton 10.0".to_string()));
    assert!(all.contains(&"in-game settings: async off".to_string()));
    let story = crate::progress::timeline(&ev, ev.now(), 10);
    assert!(story
        .iter()
        .any(|i| matches!(i, crate::progress::Item::Event { text, .. }
        if text.starts_with("3 things changed since the start before"))));
}

/// "Works on Proton 10.0 by itself": only after it has really shown that, with nothing added, and
/// then no settings are suggested and the ones it doesn't need are named.
#[test]
fn a_proton_that_works_by_itself_is_noted() {
    let mut ev = halo_nov27(false);
    ev.now = Some(at(2026, 11, 28, 12, 0, 0));
    assert_eq!(works_by_itself(&ev), None, "it only ever crashed");
    let on = |h| at(2026, 11, 27, h, 0, 0);
    played(&mut ev, on(9), 25, "Proton 10.0", false);
    assert_eq!(works_by_itself(&ev), None, "one run isn't enough");
    // With a setting on: says nothing about the Proton alone.
    played(&mut ev, on(11), 70, "Proton 10.0", false);
    ev.sessions.last_mut().unwrap().settings = vec!["PROTON_NO_ESYNC=1".into()];
    assert_eq!(works_by_itself(&ev), None);
    played(&mut ev, on(14), 30, "Proton 10.0", false);
    ev.user_options = "PROTON_ENABLE_WAYLAND=1 %command%".into();
    let b = works_by_itself(&ev).unwrap();
    assert_eq!(
        (b.proton.as_str(), b.starts, b.minutes),
        ("Proton 10.0", 2, 55)
    );
    assert_eq!(b.extra, ["PROTON_ENABLE_WAYLAND=1"]);
    assert!(!suggest(&ev).iter().any(|s| s.id.starts_with("players_")));
    // A program in the launch options counts as something added.
    let mut wrapped = ev.clone();
    for s in &mut wrapped.sessions {
        s.through = "gamemoderun".into();
    }
    assert_eq!(works_by_itself(&wrapped), None);
    // Nothing to add or switch is suggested, until something goes wrong with an addition.
    let adds = |ev: &Evidence| {
        suggest(ev)
            .iter()
            .any(|s| s.status == Status::New && (s.fix.is_some() || s.switch_tool.is_some()))
    };
    assert!(!adds(&ev));
    let mut later = ev.clone();
    played(&mut later, on(20), 5, "Proton 10.0", true);
    later.sessions.last_mut().unwrap().settings = vec!["PROTON_ENABLE_WAYLAND=1".into()];
    let b = works_by_itself(&later).unwrap();
    assert_eq!(
        (b.crashed, b.crashed_with.join(" ")),
        (1, "PROTON_ENABLE_WAYLAND=1".into())
    );
    assert!(b
        .line()
        .contains("crashed once since then with: PROTON_ENABLE_WAYLAND=1"));
    assert!(adds(&later));
    // It froze lately: silence isn't enough any more, only "ran fine" is.
    let mut quiet = ev.clone();
    let key = crate::notes::key(at(2026, 11, 24, 13, 55, 36));
    quiet.notes.notes.insert(
        key,
        crate::notes::RunNote {
            kind: "froze".into(),
            ..Default::default()
        },
    );
    assert_eq!(works_by_itself(&quiet), None);
    // A crash on it with nothing added takes it back.
    played(&mut ev, on(18), 5, "Proton 10.0", true);
    assert_eq!(works_by_itself(&ev), None);
}
