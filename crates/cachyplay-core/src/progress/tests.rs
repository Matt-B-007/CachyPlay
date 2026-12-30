// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
fn several_changes_at_once_are_named_and_short_runs_add_up() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.fixes.fixes.push(Fix {
        id: "shader_cache".into(),
        label: "Fresh shader cache".into(),
        applied_at: "2026-11-25T19:01:00-08:00".into(),
        ..Default::default()
    });
    let p = progress(&ev, t(NOW));
    assert!(
        p.headline
            .contains("2 changes at once (Start in Direct3D 12, Fresh shader cache)"),
        "{}",
        p.headline
    );
    // SHRED: a 170-second clean start counts its real time.
    ev.sessions.push(session("2026-11-25 20:00:00", 3));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.clean_secs, 180);
}

use super::*;
use crate::crashmatch::{CrashEvent, GpuFault};
use crate::fixes::{Fix, GameFixes};

fn t(s: &str) -> DateTime {
    crate::clock::parse(s, "%Y-%m-%d %H:%M:%S").unwrap()
}
fn session(start: &str, mins: i64) -> Session {
    Session {
        app_id: "1".into(),
        start: t(start),
        end: Some(t(start) + crate::clock::mins(mins)),
        source: "Steam",
        through: String::new(),
        tool: Some("proton-cachyos".into()),
        settings: vec![],
        args: vec![],
    }
}
fn crash(at: &str) -> CrashEvent {
    CrashEvent {
        at: t(at),
        app_id: Some("1".into()),
        faults: vec![GpuFault {
            at: t(at),
            xid: Some(109),
            ..Default::default()
        }],
    }
}
fn halo() -> Evidence {
    // Crashes 4, 3 and 9 minutes in: a clean run needs 18 minutes.
    Evidence {
        app_id: "1".into(),
        game_name: "Halo".into(),
        sessions: vec![
            session("2026-11-25 16:00:00", 5),
            session("2026-11-25 17:00:00", 4),
            session("2026-11-25 18:00:00", 10),
        ],
        events: vec![
            crash("2026-11-25 16:04:00"),
            crash("2026-11-25 17:03:00"),
            crash("2026-11-25 18:09:00"),
        ],
        ..Default::default()
    }
}
fn with_fix(mut ev: Evidence, at: &str) -> Evidence {
    ev.fixes = GameFixes {
        app_id: "1".into(),
        fixes: vec![Fix {
            id: "d3d12".into(),
            label: "Start in Direct3D 12".into(),
            applied_at: format!("{}-08:00", t(at).strftime("%Y-%m-%dT%H:%M:%S")),
            ..Default::default()
        }],
    };
    ev
}
const NOW: &str = "2026-11-26 12:00:00";

#[test]
fn clean_run_is_twice_the_longest_crash() {
    let ev = halo();
    let p = progress(&ev, t(NOW));
    assert_eq!(p.needed_secs, 18 * 60);
    assert!(
        p.needed_text.contains("within 3–9 min"),
        "{}",
        p.needed_text
    );
    assert_eq!(p.stage, Stage::NotWorking);
    assert_eq!(p.light, Light::Red);
    // Limits: never under 10 minutes or over an hour.
    let mut quick = halo();
    quick.events = vec![crash("2026-11-25 16:00:20")];
    assert_eq!(progress(&quick, t(NOW)).needed_secs, MIN_CLEAN);
    let none = Evidence {
        app_id: "1".into(),
        ..Default::default()
    };
    assert_eq!(progress(&none, t(NOW)).needed_secs, DEFAULT_CLEAN);
}

#[test]
fn steps_from_testing_to_works_with_a_fix() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    // Old crashes don't count any more: testing, not red.
    let p = progress(&ev, t(NOW));
    assert_eq!((p.stage, p.light), (Stage::Testing, Light::Yellow));
    assert!(p.headline.contains("Start in Direct3D 12"));
    // Playing now.
    ev.sessions.push(Session {
        end: None,
        ..session("2026-11-26 11:48:00", 0)
    });
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::Testing);
    assert!(
        p.detail
            .as_deref()
            .unwrap()
            .starts_with("Playing now, 12 min of 18 min"),
        "{:?}",
        p.detail
    );
    ev.sessions.pop();
    // Too short to count.
    ev.sessions.push(session("2026-11-25 19:10:00", 12));
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::Testing);
    // One clean run: seems to work.
    ev.sessions.push(session("2026-11-25 20:00:00", 25));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
    // Two more clean runs: works with a fix.
    ev.sessions.push(session("2026-11-25 21:00:00", 20));
    ev.sessions.push(session("2026-11-25 22:00:00", 20));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::WorksWithFix);
    assert_eq!(p.headline, "Works with a fix: Start in Direct3D 12");
    assert_eq!(
        p.light,
        Light::Green,
        "working with a fix is green, not amber"
    );
    assert_eq!(fix_short(&p.fix_label.clone().unwrap()), "Direct3D 12");
    // A new crash after the fix: not working again.
    ev.sessions.push(session("2026-11-26 10:00:00", 8));
    ev.events.push(crash("2026-11-26 10:07:00"));
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::NotWorking);
}

#[test]
fn cachyplay_off_starts_count_only_when_the_fix_is_in_steam() {
    // Moon Sweepers: CachyPlay applies -force-d3d12. CachyPlay has started the game before.
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.fixes.fixes[0].args = vec!["-force-d3d12".into()];
    let launch = |at: &str| crate::wrapper::LaunchRecord {
        app_id: "1".into(),
        started_at: format!("{}-08:00", t(at).strftime("%Y-%m-%dT%H:%M:%S")),
        ..Default::default()
    };
    ev.launches = vec![launch("2026-11-25 18:00:00")];
    // Three long runs with CachyPlay off and nothing in Steam: the fix wasn't used.
    for at in [
        "2026-11-25 20:00:00",
        "2026-11-25 21:00:00",
        "2026-11-25 22:00:00",
    ] {
        ev.sessions.push(session(at, 30));
    }
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::Testing, "{p:?}");
    assert_eq!(p.clean_runs, 0);
    let rows = timeline(&ev, t(NOW), 20);
    assert!(rows.iter().any(|r| matches!(r, Item::Run(x) if x.counts.as_deref() == Some("CachyPlay was off, so the fix wasn't used: doesn't count"))));
    // A crash with CachyPlay off and no fix doesn't count against the fix either.
    ev.sessions.push(session("2026-11-25 23:00:00", 8));
    ev.events.push(crash("2026-11-25 23:07:00"));
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::Testing);
    // With -dx12 typed in Steam they count, even though CachyPlay's spelling differs.
    for s in ev
        .sessions
        .iter_mut()
        .filter(|s| s.start > t("2026-11-25 19:30:00") && s.start < t("2026-11-25 22:30:00"))
    {
        s.args = vec!["-dx12".into()];
    }
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::WorksWithFix, "{p:?}");
    let rows = timeline(&ev, t(NOW), 20);
    assert!(rows.iter().any(|r| matches!(r, Item::Run(x) if x.fix_in_steam && x.counts.as_deref().is_some_and(|c| c.contains("counts too")))));
    // Starts through CachyPlay always count.
    let mut ev2 = with_fix(halo(), "2026-11-25 19:00:00");
    ev2.fixes.fixes[0].args = vec!["-force-d3d12".into()];
    for at in [
        "2026-11-25 20:00:00",
        "2026-11-25 21:00:00",
        "2026-11-25 22:00:00",
    ] {
        ev2.sessions.push(session(at, 30));
        ev2.launches.push(launch(at));
    }
    assert_eq!(progress(&ev2, t(NOW)).stage, Stage::WorksWithFix);
}

#[test]
fn a_fix_typed_into_steam_counts_as_a_fix() {
    // Crashed, then -dx12 was typed into Steam's launch options; CachyPlay applied nothing.
    let mut ev = halo();
    for at in ["2026-11-25 20:00:00", "2026-11-25 21:00:00"] {
        let mut s = session(at, 20);
        s.args = vec!["-dx12".into()];
        ev.sessions.push(s);
    }
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
    assert_eq!(p.headline, "Testing a fix: Start in Direct3D 12");
    assert_eq!(p.steam_fix.as_deref(), Some("-dx12"));
    let mut s = session("2026-11-25 22:00:00", 30);
    s.args = vec!["-dx12".into()];
    ev.sessions.push(s);
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::WorksWithFix, "{p:?}");
    assert_eq!(p.light, Light::Green);
    assert_eq!(p.headline, "Works with a fix: Start in Direct3D 12");
    assert_eq!(p.clean_runs, 3);
    // Clean runs with the same options as the crashes are still just "Runs fine again".
    let mut plain = halo();
    plain.sessions.push(session("2026-11-25 20:00:00", 30));
    let p = progress(&plain, t(NOW));
    assert_eq!(p.headline, "Runs fine again");
    assert!(p.steam_fix.is_none());
    assert_eq!(option_name("-force-vulkan"), "Start in Vulkan");
    assert_eq!(option_name("PROTON_USE_WINED3D=1"), "PROTON_USE_WINED3D=1");
}

#[test]
fn every_launch_time_fix_must_be_in_steam_to_count() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.fixes.fixes[0].args = vec!["-force-d3d12".into()];
    let mut second = ev.fixes.fixes[0].clone();
    second.id = "other".into();
    second.label = "Other setting".into();
    second.args = vec![];
    second.env = [("DXVK_ASYNC".to_string(), "1".to_string())]
        .into_iter()
        .collect();
    second.applied_at = "2026-11-25T18:00:00-08:00".into();
    ev.fixes.fixes.push(second);
    ev.launches = vec![crate::wrapper::LaunchRecord {
        app_id: "1".into(),
        started_at: "2026-11-25T17:00:00-08:00".into(),
        ..Default::default()
    }];
    // -dx12 was in Steam during the crashes too, so it isn't what made the difference.
    for s in ev.sessions.iter_mut() {
        s.args = vec!["-dx12".into()];
    }
    for at in [
        "2026-11-25 20:00:00",
        "2026-11-25 21:00:00",
        "2026-11-25 22:00:00",
    ] {
        let mut s = session(at, 30);
        s.args = vec!["-dx12".into()];
        ev.sessions.push(s);
    }
    assert_eq!(
        progress(&ev, t(NOW)).clean_runs,
        0,
        "only one of the two fixes is in Steam"
    );
    for s in ev.sessions.iter_mut() {
        if !s.args.is_empty() {
            s.settings = vec!["DXVK_ASYNC=1".into()];
        }
    }
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::WorksWithFix);
}

/// A start that ended after 12 s, right after a Proton switch, gets asked about. "I closed it
/// myself" removes it from the evidence; "it crashed" makes it count as a crash.
#[test]
fn short_starts_after_a_change_are_asked_about() {
    let mut ev = Evidence {
        app_id: "1".into(),
        ..Default::default()
    };
    let mut s = session("2026-11-28 21:40:00", 0);
    s.end = Some(t("2026-11-28 21:40:12"));
    ev.sessions.push(s);
    ev.switched_tool = Some("GE-Proton11-12".into());
    ev.switched_at = Some(t("2026-11-28 21:30:00"));
    let now = t("2026-11-29 10:00:00");
    let ask = progress(&ev, now).ask.expect("asked about the short start");
    assert_eq!(
        (ask.secs, ask.after.as_str()),
        (12, "Switch to GE-Proton11-12")
    );
    assert_eq!(ask.start, "2026-11-28T21:40:00");
    let crashes: Vec<&crate::crashmatch::CrashEvent> = Vec::new();
    // Answered: no more asking, and the answer decides how it counts.
    let note = |kind: &str| crate::notes::RunNote {
        kind: kind.into(),
        online: None,
        ..Default::default()
    };
    ev.notes.notes.insert(ask.start.clone(), note("quit"));
    assert!(progress(&ev, now).ask.is_none());
    assert!(ev.runs(&crashes).is_empty());
    ev.notes.notes.insert(ask.start.clone(), note("crash"));
    assert_eq!(
        ev.runs(&crashes)[0].outcome,
        crate::history::Outcome::Crashed
    );
    // A week later it isn't worth asking.
    ev.notes.notes.clear();
    assert!(progress(&ev, t("2026-12-06 10:00:00")).ask.is_none());
}

/// A Unity game ignores -dx12, so a start with only -dx12 typed in Steam didn't run in Direct3D 12,
/// even without a game log to prove it. An unknown engine still counts it.
#[test]
fn an_option_the_engine_ignores_counts_for_nothing() {
    let mut ev = Evidence {
        app_id: "1".into(),
        engine: crate::engine::Engine::Unity,
        ..Default::default()
    };
    let mut s = session("2026-11-25 21:00:00", 0);
    s.end = Some(t("2026-11-25 22:00:00"));
    s.args = vec!["-dx12".into()];
    let names =
        |ev: &Evidence| -> Vec<String> { factors(ev, &s).into_iter().map(|x| x.0).collect() };
    assert!(
        !names(&ev).iter().any(|n| n.contains("Direct3D 12")),
        "{:?}",
        names(&ev)
    );
    ev.engine = crate::engine::Engine::Unknown;
    assert!(
        names(&ev).iter().any(|n| n.contains("Direct3D 12")),
        "{:?}",
        names(&ev)
    );
    let before = session("2026-11-24 21:00:00", 0);
    assert!(new_options(crate::engine::Engine::Unity, &s, &before).is_empty());
    assert_eq!(
        new_options(crate::engine::Engine::Unreal, &s, &before),
        vec!["-dx12".to_string()]
    );
}

/// -dx12 typed in Steam, but the game's own log says it ran in Direct3D 11: that start doesn't
/// count as a Direct3D 12 start. A log saying Direct3D 12 counts even without an option.
#[test]
fn the_games_log_decides_the_graphics_mode() {
    let mut ev = Evidence {
        app_id: "1".into(),
        ..Default::default()
    };
    let mut s = session("2026-11-25 21:00:00", 0);
    s.end = Some(t("2026-11-25 22:00:00"));
    s.args = vec!["-dx12".into()];
    ev.run_graphics = vec![(t("2026-11-25 22:00:30"), "Direct3D 11".into())];
    let names: Vec<String> = factors(&ev, &s).into_iter().map(|x| x.0).collect();
    assert!(
        !names.iter().any(|n| n.contains("Direct3D 12")),
        "{names:?}"
    );
    assert_eq!(graphics_for(&ev, &s).as_deref(), Some("Direct3D 11"));
    s.args.clear();
    ev.run_graphics = vec![(t("2026-11-25 21:30:00"), "Direct3D 12".into())];
    let names: Vec<String> = factors(&ev, &s).into_iter().map(|x| x.0).collect();
    assert!(
        names.contains(&"Start in Direct3D 12".to_string()),
        "{names:?}"
    );
    // A log from another start says nothing about this one.
    ev.run_graphics = vec![(t("2026-11-26 09:00:00"), "Direct3D 12".into())];
    assert!(graphics_for(&ev, &s).is_none());
}

/// Two long starts after the crashes with nothing in common (a Proton switch in one, -dx12 in
/// the other): no single change gets the credit, and the newest isn't named either.
#[test]
fn mixed_changes_are_called_several_changes() {
    let mut ev = Evidence {
        app_id: "1".into(),
        game_name: "Mixed".into(),
        ..Default::default()
    };
    let mut run = |at: &str, secs: i64, tool: &str, args: &[&str]| {
        let mut s = session(at, 0);
        s.end = Some(t(at) + crate::clock::secs(secs));
        s.tool = Some(tool.into());
        s.args = args.iter().map(|a| a.to_string()).collect();
        ev.sessions.push(s);
    };
    run("2026-11-25 21:04:10", 8, "proton_experimental", &[]);
    run("2026-11-25 21:06:03", 9, "proton_experimental", &[]);
    run("2026-11-25 22:00:00", 3_600, "GE-Proton11-11-x86_64", &[]);
    run(
        "2026-11-26 10:00:00",
        3_600,
        "proton_experimental",
        &["-dx12"],
    );
    for at in ["2026-11-25 21:04:18", "2026-11-25 21:06:12"] {
        ev.events.push(crash(at));
    }
    ev.switched_tool = Some("GE-Proton11-11-x86_64".into());
    ev.switched_at = Some(t("2026-11-25 21:30:00"));
    let p = progress(&ev, t("2026-11-28 17:00:00"));
    assert!(
        p.headline.ends_with(": several changes went in together"),
        "{p:?}"
    );
    assert!(p
        .detail
        .unwrap()
        .contains("didn't all have the same changes"));
    assert!(p.steam_fix.is_none());
    assert_eq!(fix_short(SEVERAL), "several changes");
}

/// SHRED A BILLION (bug report Nov 30): a 39-second try in Direct3D 12 on another Proton got past
/// the old crash point (8–9 s), but every clean run since was on GE-Proton. The short try mustn't
/// hide that: the clean runs get the credit, and the report doesn't claim they differed.
#[test]
fn a_short_try_with_another_setup_doesnt_hide_what_the_clean_runs_share() {
    let mut ev = Evidence {
        app_id: "1".into(),
        game_name: "Shred".into(),
        ..Default::default()
    };
    let mut run = |at: &str, secs: i64, tool: &str, args: &[&str]| {
        let mut s = session(at, 0);
        s.end = Some(t(at) + crate::clock::secs(secs));
        s.tool = Some(tool.into());
        s.args = args.iter().map(|a| a.to_string()).collect();
        ev.sessions.push(s);
    };
    run("2026-11-25 21:04:10", 8, "proton_experimental", &[]);
    run("2026-11-25 21:06:03", 9, "proton-cachyos-slr", &[]);
    run("2026-11-25 21:07:36", 39, "proton-cachyos-slr", &["-dx12"]);
    run("2026-11-26 08:10:21", 17_760, "GE-Proton11-11-x86_64", &[]);
    run("2026-11-28 18:32:07", 960, "GE-Proton11-11-x86_64", &[]);
    for at in ["2026-11-25 21:04:18", "2026-11-25 21:06:12"] {
        ev.events.push(crash(at));
    }
    ev.switched_tool = Some("GE-Proton11-11-x86_64".into());
    ev.switched_at = Some(t("2026-11-25 21:09:39"));
    let p = progress(&ev, t("2026-11-30 22:00:00"));
    assert!(p.headline.contains("GE-Proton11-11"), "{p:?}");
    let detail = p.detail.unwrap_or_default();
    assert!(
        !detail.contains("didn't all have the same changes"),
        "{detail}"
    );
    assert!(detail.contains("Every clean run had it"), "{detail}");
}

/// SHRED A BILLION (bug report Nov 28): crashed at 8–9 s; then Direct3D 12, GE-Proton, a fresh
/// shader cache and NVIDIA raw access chains off went on and off over several starts. Only
/// Direct3D 12 (CachyPlay's at first, then -dx12 typed in Steam) was in every start since.
#[test]
fn credit_goes_to_what_every_clean_start_shared() {
    let mut ev = Evidence {
        app_id: "1".into(),
        game_name: "SHRED A BILLION".into(),
        ..Default::default()
    };
    let mut run = |at: &str, secs: i64, tool: &str, fixes: &[&str], args: &[&str]| {
        let mut s = session(at, 0);
        s.end = Some(t(at) + crate::clock::secs(secs));
        s.tool = Some(tool.into());
        s.args = args.iter().map(|a| a.to_string()).collect();
        ev.sessions.push(s);
        let mut applied: Vec<String> = fixes.iter().map(|f| format!("Fix: {f}")).collect();
        applied.push("Use the graphics card".into());
        ev.launches.push(crate::wrapper::LaunchRecord {
            app_id: "1".into(),
            started_at: format!("{}-08:00", t(at).strftime("%Y-%m-%dT%H:%M:%S")),
            runtime_secs: secs as f64,
            applied,
            ..Default::default()
        });
    };
    run("2026-11-25 21:04:10", 8, "proton_experimental", &[], &[]);
    run("2026-11-25 21:06:03", 9, "proton-cachyos-slr", &[], &[]);
    run(
        "2026-11-25 21:07:36",
        39,
        "proton-cachyos-slr",
        &["Start in Direct3D 12"],
        &[],
    );
    run(
        "2026-11-25 21:22:34",
        30,
        "GE-Proton11-11-x86_64",
        &["Start in Direct3D 12", "Fresh shader cache"],
        &[],
    );
    run(
        "2026-11-25 21:32:03",
        180,
        "GE-Proton11-11-x86_64",
        &["Fresh shader cache", "NVIDIA raw access chains off"],
        &["-dx12"],
    );
    run(
        "2026-11-26 08:10:21",
        17_762,
        "GE-Proton11-11-x86_64",
        &["Fresh shader cache", "NVIDIA raw access chains off"],
        &["-dx12"],
    );
    for (at, x) in [("2026-11-25 21:04:18", 109), ("2026-11-25 21:06:12", 109)] {
        let mut c = crash(at);
        c.faults[0].xid = Some(x);
        ev.events.push(c);
    }
    ev.fixes.fixes = ["Fresh shader cache", "NVIDIA raw access chains off"]
        .iter()
        .enumerate()
        .map(|(i, l)| crate::fixes::Fix {
            id: format!("f{i}"),
            label: l.to_string(),
            env: [("X".to_string(), "1".to_string())].into_iter().collect(),
            args: vec![],
            applied_at: if i == 0 {
                "2026-11-25T21:08:27-08:00"
            } else {
                "2026-11-25T21:31:04-08:00"
            }
            .into(),
            temporary: false,
            verdict: None,
        })
        .collect();
    ev.switched_tool = Some("GE-Proton11-11-x86_64".into());
    ev.switched_at = Some(t("2026-11-25 21:09:39"));
    let p = progress(&ev, t("2026-11-28 17:00:00"));
    assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
    assert_eq!(p.headline, "Testing a fix: Start in Direct3D 12");
    assert_eq!(p.steam_fix.as_deref(), Some("-dx12"));
    // Without the 21:07 start, Direct3D 12, the cache and the NVIDIA switch can't be told apart.
    ev.sessions.retain(|s| s.start != t("2026-11-25 21:07:36"));
    let p = progress(&ev, t("2026-11-28 17:00:00"));
    assert!(p.headline.contains(" or "), "{p:?}");
    assert!(p.detail.unwrap().contains("can't tell which one helped"));
    // If CachyPlay's Direct3D 12 gave a black screen, that rules out its version, not -dx12:
    // CachyPlay then can't tell -dx12 from the NVIDIA switch, and says so.
    ev.notes.notes.insert(
        "2026-11-25T21:22:34".into(),
        crate::notes::RunNote {
            kind: "black_screen".into(),
            online: None,
            ..Default::default()
        },
    );
    let p = progress(&ev, t("2026-11-28 17:00:00"));
    assert_eq!(
        p.fix_label.as_deref(),
        Some("NVIDIA raw access chains off or Start in Direct3D 12"),
        "{p:?}"
    );
}

#[test]
fn a_game_that_never_crashed_is_just_playing() {
    let mut ev = Evidence {
        app_id: "1".into(),
        ..Default::default()
    };
    ev.sessions.push(session("2026-11-24 20:00:00", 60));
    let mut s = session("2026-11-26 11:40:00", 0);
    s.end = None;
    ev.sessions.push(s);
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::RunsFine, "{p:?}");
    assert_eq!(p.light, Light::Green);
    assert_eq!(p.headline, "Playing now");
    assert!(p.playing_secs.is_some());
}

#[test]
fn same_option_spellings() {
    assert!(same_option("-force-d3d12", "-dx12"));
    assert!(same_option("-force-d3d12", "-force-d3d12"));
    assert!(!same_option("-force-d3d12", "-dx11"));
    assert!(!same_option("-force-vulkan", "-dx12"));
}

#[test]
fn two_runs_adding_up_to_an_hour_are_enough() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.sessions.push(session("2026-11-25 20:00:00", 40));
    ev.sessions.push(session("2026-11-25 21:00:00", 30));
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::WorksWithFix);
}

#[test]
fn online_only_problems_count_only_online_runs() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.notes.online_only = true;
    ev.sessions.push(session("2026-11-25 20:00:00", 30));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::Testing);
    assert_eq!(p.ask_online.as_deref(), Some("2026-11-25T20:00:00"));
    ev.notes.notes.insert(
        "2026-11-25T20:00:00".into(),
        RunNote {
            kind: "fine".into(),
            online: Some(true),
            ..Default::default()
        },
    );
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::SeemsToWork);
}

#[test]
fn your_answer_wins() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.fixes.fixes[0].verdict = Some(false);
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::NotWorking);
    ev.fixes.fixes[0].verdict = Some(true);
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::WorksWithFix);
    // Saying "it stuttered" counts as a problem even without a driver crash.
    ev.fixes.fixes[0].verdict = None;
    ev.sessions.push(session("2026-11-25 20:00:00", 30));
    ev.notes.notes.insert(
        "2026-11-25T20:00:00".into(),
        RunNote {
            kind: "stutter".into(),
            online: None,
            ..Default::default()
        },
    );
    assert_eq!(progress(&ev, t(NOW)).stage, Stage::NotWorking);
}

#[test]
fn crashes_followed_by_clean_play_are_not_red() {
    let mut ev = halo();
    ev.sessions.push(session("2026-11-25 20:00:00", 40));
    let p = progress(&ev, t(NOW));
    assert_eq!((p.stage, p.light), (Stage::RunsFine, Light::Green));
}

#[test]
fn timeline_reads_like_a_story() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.sessions.push(session("2026-11-25 20:00:00", 25));
    ev.sessions.push(Session {
        end: Some(t("2026-11-25 21:00:00")),
        ..session("2026-11-25 21:00:00", 0)
    });
    let items = timeline(&ev, t(NOW), 10);
    let texts: Vec<String> = items
        .iter()
        .map(|i| match i {
            Item::Run(r) => format!("{} | {}", r.text, r.counts.clone().unwrap_or_default()),
            Item::Event { text, .. } => format!("-- {text}"),
        })
        .collect();
    assert_eq!(
        texts[0],
        "Closed after 0 s | too short to count (needs 18 min)"
    );
    assert_eq!(texts[1], "No crash seen · 25 min | ✓ clean run 1 of 3");
    assert_eq!(texts[2], "-- Turned on: Start in Direct3D 12");
    assert_eq!(texts[3], "Graphics crash after 9 min | ");
    assert_eq!(
        timeline(&ev, t(NOW), 2)
            .iter()
            .filter(|i| matches!(i, Item::Run(_)))
            .count(),
        2
    );
}

/// Steam updated the game half an hour before its first start, which crashed: the update shows
/// at the bottom of the story, though it came before the first start.
#[test]
fn a_game_update_just_before_the_first_start_is_shown() {
    let mut ev = halo();
    ev.game_updated = Some(t("2026-11-25 15:30:00"));
    let has_update = |ev: &Evidence| {
        timeline(ev, t(NOW), 12)
            .iter()
            .any(|i| matches!(i, Item::Event { what: "game", .. }))
    };
    assert!(has_update(&ev));
    // An update days before isn't part of this story.
    ev.game_updated = Some(t("2026-11-20 18:30:00"));
    assert!(!has_update(&ev));
}

/// Two clean runs adding up to an hour confirm a fix; the story says so at the second, instead of
/// "clean run 2 of 3" next to "Works with a fix" (bug report Nov 30).
#[test]
fn two_long_clean_runs_say_the_fix_is_confirmed() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.sessions.push(session("2026-11-25 20:00:00", 50));
    ev.sessions.push(session("2026-11-25 21:00:00", 30));
    ev.sessions.push(session("2026-11-25 22:00:00", 30));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::WorksWithFix);
    let counts: Vec<String> = timeline(&ev, t(NOW), 12)
        .iter()
        .filter_map(|i| match i {
            Item::Run(r) => r.counts.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(
        counts[..3],
        [
            "✓ clean run".to_string(),
            "✓ clean run 2: fix confirmed (over an hour in all)".to_string(),
            "✓ clean run 1 of 3".to_string()
        ]
    );
}

/// "Why 18 min?" has an answer, and testing has one name from the first start to the second
/// clean run.
#[test]
fn testing_has_one_name_and_its_length_is_explained() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    let p = progress(&ev, t(NOW));
    assert!(p.headline.starts_with("Testing a fix: "), "{}", p.headline);
    assert!(p.testing_a_change());
    // It has been started: known while a change is on too, so no other Proton is suggested.
    assert!(p.played);
    assert!(!progress(&halo(), t(NOW)).testing_a_change());
    assert!(
        p.needed_why.contains("within 3–9 min") && p.needed_why.contains("twice"),
        "{}",
        p.needed_why
    );
    assert_eq!(p.trouble.as_deref(), Some("crashes after 3–9 min"));
    ev.sessions.push(session("2026-11-25 20:00:00", 25));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::SeemsToWork);
    assert!(p.headline.starts_with("Testing a fix: "), "{}", p.headline);
}

/// SHRED A BILLION (bug report Dec 2): it worked with a fix for a week, the NVIDIA driver
/// updated, and every start crashed after. That's "Stopped working after a driver update", the
/// driver check looks at that update (not the one before the first crash ever), the fix isn't
/// blamed, and trying another Proton comes first.
fn shred_after_driver_update() -> Evidence {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    for (at, mins) in [
        ("2026-11-26 08:00:00", 296),
        ("2026-11-28 18:00:00", 16),
        ("2026-12-01 19:50:00", 6),
    ] {
        ev.sessions.push(session(at, mins));
    }
    for at in ["2026-12-02 20:19:00", "2026-12-02 20:23:00"] {
        let mut s = session(at, 0);
        s.end = Some(t(at) + crate::clock::secs(9));
        ev.sessions.push(s);
    }
    ev.events.push(crash("2026-12-02 20:19:05"));
    ev.events.push(crash("2026-12-02 20:23:05"));
    ev.driver_updates = vec![
        crate::evidence::DriverUpdate {
            at: t("2026-11-20 10:00:00"),
            package: "nvidia-utils".into(),
            from: "620.70.06-1".into(),
            to: "620.73.04-1".into(),
        },
        crate::evidence::DriverUpdate {
            at: t("2026-12-02 18:32:12"),
            package: "nvidia-utils".into(),
            from: "620.73.04-1".into(),
            to: "620.85.02-1".into(),
        },
    ];
    ev
}

#[test]
fn a_driver_update_that_broke_a_working_game_is_named() {
    let ev = shred_after_driver_update();
    let now = t("2026-12-02 20:30:00");
    let p = progress(&ev, now);
    assert_eq!(p.stage, Stage::NotWorking, "{p:?}");
    assert_eq!(p.headline, "Stopped working after a driver update");
    assert_eq!(
        p.broke_after.as_deref(),
        Some("Dec 2 (620.73.04 → 620.85.02)")
    );
    let c = crate::advice::driver_context(&ev).unwrap();
    assert_eq!(c.first_crash, t("2026-12-02 20:19:05"));
    assert_eq!(c.version_change.unwrap().to, "620.85.02-1");
    // The fix ran clean before the update: crashes after it don't count against the fix.
    assert_eq!(ev.status_of("d3d12"), crate::advice::Status::Worked);
    assert!(ev.clean_runs_since(t("2026-11-25 19:00:00")) >= 3);
    let s = crate::advice::suggest(&ev);
    let reg = s
        .iter()
        .find(|x| x.id == "driver_regression")
        .expect("driver rule");
    assert!(
        reg.steps[0].starts_with("First try another Proton"),
        "{:?}",
        reg.steps
    );
    assert!(reg
        .why
        .iter()
        .any(|w| w.contains("620.73.04-1 → 620.85.02-1")));
}

/// SHRED A BILLION (bug report Dec 2, later): after the crashes, proton-cachyos-slr was chosen in
/// Steam and ran 16 min clean. That's a fix being tested, not "Runs fine again".
#[test]
fn a_proton_chosen_in_steam_is_a_fix_being_tested() {
    let mut ev = halo();
    let mut s = session("2026-11-25 20:00:00", 16);
    s.tool = Some("proton-cachyos-slr".into());
    ev.sessions.push(s);
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::SeemsToWork, "{p:?}");
    assert_eq!(p.headline, "Testing a fix: Switch to proton-cachyos-slr");
    assert_eq!(p.steam_tool.as_deref(), Some("proton-cachyos-slr"));
    assert!(p
        .detail
        .unwrap_or_default()
        .contains("on proton-cachyos-slr (chosen in Steam)"));
}

/// When a working game breaks, a newer build of the Proton it worked on is named first; and a
/// game set to a Proton that's gone gets told so, with the newest of that family to switch to.
#[test]
fn newer_and_missing_protons_are_named() {
    let tool = |n: &str| crate::compat::Tool {
        name: n.into(),
        folder: n.into(),
        display: n.into(),
        ..Default::default()
    };
    let mut ev = shred_after_driver_update();
    for s in &mut ev.sessions {
        s.tool = Some("GE-Proton11-11".into());
    }
    ev.tools = vec![tool("GE-Proton10-25"), tool("GE-Proton11-12")];
    let s = crate::advice::suggest(&ev);
    let reg = s.iter().find(|x| x.id == "driver_regression").unwrap();
    assert!(
        reg.steps[0].contains("GE-Proton11-12 is newer than GE-Proton11-11"),
        "{:?}",
        reg.steps
    );
    ev.forced_tool = Some("GE-Proton11-11".into());
    let s = crate::advice::suggest(&ev);
    let gone = s
        .iter()
        .find(|x| x.id == "proton_missing")
        .expect("missing Proton");
    assert_eq!(gone.title, "GE-Proton11-11 isn't installed any more");
    assert_eq!(gone.switch_tool.as_ref().unwrap().name, "GE-Proton11-12");
    // Steam's own Protons are installed by Steam when needed: never "missing".
    ev.forced_tool = Some("proton_9".into());
    assert!(!crate::advice::suggest(&ev)
        .iter()
        .any(|x| x.id == "proton_missing"));
}

fn quiet_game() -> Evidence {
    Evidence {
        app_id: "1".into(),
        game_name: "Carrots".into(),
        ..Default::default()
    }
}

#[test]
fn games_played_before_steams_log_use_steams_own_record() {
    let last = crate::clock::utc_seconds(t("2026-03-03 12:00:00"));
    // Played for hours, long ago, no crash seen: it runs fine, and says when it was played.
    let mut ev = quiet_game();
    ev.steam_play = Some(crate::steam::PlayRecord {
        last_played: Some(last),
        minutes: Some(600),
    });
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::RunsFine);
    assert!(p.played);
    assert_eq!(p.last_played, Some(last));
    let d = p.detail.clone().unwrap_or_default();
    assert!(
        d.contains("Last played Mar 3, 2026, 10 hours in all"),
        "{d}"
    );
    // Only a quick look: not sure yet.
    ev.steam_play = Some(crate::steam::PlayRecord {
        last_played: Some(last),
        minutes: Some(3),
    });
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::Unknown);
    assert_eq!(p.headline, "Not enough play to tell");
    assert!(p.played);
    // Never started.
    ev.steam_play = Some(crate::steam::PlayRecord::default());
    let p = progress(&ev, t(NOW));
    assert_eq!(p.headline, "Not played yet");
    assert!(!p.played);
}

#[test]
fn a_start_before_cachyplay_was_on_asks_for_one_more() {
    let mut ev = quiet_game();
    ev.cachyplay_on = true;
    ev.sessions = vec![session("2026-11-25 16:00:00", 1)];
    let why = started_before_on(&ev).expect("asks for another start");
    assert!(why.contains("turned on after the last start"), "{why}");
    assert!(why.contains("Start the game once more"), "{why}");
    assert!(!why.contains("hung"), "{why}");
    // Still running from before CachyPlay was on.
    ev.sessions[0].end = None;
    assert!(started_before_on(&ev).unwrap().contains("It's running now"));
    // Once a start went through CachyPlay, there's nothing to say.
    ev.launches.push(crate::wrapper::LaunchRecord {
        app_id: "1".into(),
        ..Default::default()
    });
    assert_eq!(started_before_on(&ev), None);
    // Nor with CachyPlay off.
    ev.launches.clear();
    ev.cachyplay_on = false;
    assert_eq!(started_before_on(&ev), None);
}

/// Halo, Dec 5: a fresh shader cache went on, and the next start was on another Proton too. Both
/// are named, without quotes around the pair.
#[test]
fn a_fix_and_a_proton_change_before_one_start_are_both_named() {
    let mut ev = with_fix(halo(), "2026-11-26 09:00:00");
    ev.fixes.fixes[0].label = "Fresh shader cache".into();
    ev.fixes.fixes[0].id = "shader_cache".into();
    let mut before = session("2026-11-26 08:50:00", 3);
    before.tool = Some("GE-Proton11-16-x86_64".into());
    let mut after = session("2026-11-26 09:01:00", 7);
    after.tool = Some("proton-cachyos-slr".into());
    ev.sessions.push(before);
    ev.sessions.push(after);
    ev.events.push(crash("2026-11-26 09:08:00"));
    let p = progress(&ev, t(NOW));
    assert!(
        p.headline
            .starts_with("Crashed again after 2 changes at once (")
            && p.headline.contains("Fresh shader cache")
            && p.headline.contains("Switch to proton-cachyos-slr"),
        "{}",
        p.headline
    );
}

fn say(ev: &mut Evidence, start: &str, kind: &str) {
    ev.notes.notes.insert(
        crate::notes::key(t(start)),
        crate::notes::RunNote {
            kind: kind.into(),
            ..Default::default()
        },
    );
}
fn texts(ev: &Evidence) -> Vec<String> {
    timeline(ev, t(NOW), 10)
        .iter()
        .filter_map(|i| match i {
            Item::Run(r) => Some(format!(
                "{} | {}",
                r.text,
                r.counts.clone().unwrap_or_default()
            )),
            Item::Event { .. } => None,
        })
        .collect()
}

/// A frozen picture often leaves nothing in the driver's log: the player's word decides.
#[test]
fn a_frozen_picture_counts_as_a_crash_and_silence_isnt_a_clean_run() {
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.sessions.push(session("2026-11-25 20:00:00", 25));
    // Nothing said, nothing in the log: asked about, and (with no freeze known) counted.
    let p = progress(&ev, t(NOW));
    let ask = p.ask.expect("a long start is asked about");
    assert!(ask.long);
    assert_eq!(p.clean_runs, 1);
    // It froze: a bad start, however long it ran.
    say(&mut ev, "2026-11-25 20:00:00", "froze");
    let p = progress(&ev, t(NOW));
    assert_eq!(p.clean_runs, 0);
    assert_eq!(p.stage, Stage::NotWorking);
    assert!(p.ask.is_none(), "answered already");
    assert_eq!(texts(&ev)[0], "Picture froze · 25 min | ");
    // From then on a start counts only once the player says it ran fine.
    ev.sessions.push(session("2026-11-25 20:30:00", 55));
    assert_eq!(progress(&ev, t(NOW)).clean_runs, 0);
    assert_eq!(
        texts(&ev)[0],
        "Ended after 55 min, cause unknown | did it run fine? answer to count it"
    );
    say(&mut ev, "2026-11-25 20:30:00", "fine");
    assert_eq!(progress(&ev, t(NOW)).clean_runs, 1);
    assert_eq!(texts(&ev)[0], "Ran fine · 55 min | ✓ clean run 1 of 3");
}

/// proton-cachyos keeps its folder's name when it's updated: each start still names its build, and
/// the update shows between them.
#[test]
fn each_start_names_its_proton_build_and_updates_show() {
    let mut a = session("2026-11-25 10:00:00", 25);
    let mut b = session("2026-11-25 20:00:00", 4);
    for s in [&mut a, &mut b] {
        s.tool = Some("proton-cachyos-slr".into());
    }
    let builds = serde_json::from_str(
        r#"{"tools":{"proton-cachyos-slr":[
            {"build":"proton-cachyos-11.0-20260925-slr","since":"2026-10-01T09:00:00"},
            {"build":"proton-cachyos-11.0-20261015-slr","since":"2026-11-25T18:00:00"}]}}"#,
    )
    .unwrap();
    let ev = Evidence {
        app_id: a.app_id.clone(),
        sessions: vec![a, b],
        builds,
        ..Default::default()
    };
    let got: Vec<String> = timeline(&ev, t(NOW), 10)
        .iter()
        .map(|i| match i {
            Item::Run(r) => r.tool.clone().unwrap(),
            Item::Event { text, .. } => text.clone(),
        })
        .collect();
    assert_eq!(
        got,
        [
            "proton-cachyos-slr (11.0-20261015)",
            "proton-cachyos-slr updated: proton-cachyos-11.0-20260925-slr → proton-cachyos-11.0-20261015-slr",
            "proton-cachyos-slr (11.0-20260925)",
        ]
    );
}

/// A game that has never had trouble isn't asked about, and still "ran fine".
#[test]
fn a_game_without_trouble_is_left_in_peace() {
    let ev = Evidence {
        app_id: "1".into(),
        sessions: vec![session("2026-11-25 20:00:00", 25)],
        ..Default::default()
    };
    assert!(progress(&ev, t(NOW)).ask.is_none());
    assert_eq!(texts(&ev), ["Ran fine · 25 min | "]);
}

/// Proton 10 chosen in Steam after freezes on another: a start nobody answered for isn't a clean
/// run there either, in the count or in the list.
#[test]
fn a_proton_chosen_in_steam_isnt_confirmed_by_silence() {
    let on = |start: &str, mins: i64, tool: &str| Session {
        tool: Some(tool.into()),
        ..session(start, mins)
    };
    let first = on("2026-11-24 20:00:00", 25, "GE-Proton11-12");
    let mut ev = Evidence {
        app_id: first.app_id.clone(),
        sessions: vec![
            first,
            on("2026-11-25 20:00:00", 50, "Proton 10.0"),
            on("2026-11-25 22:00:00", 50, "Proton 10.0"),
            on("2026-11-26 09:00:00", 50, "Proton 10.0"),
        ],
        ..Default::default()
    };
    say(&mut ev, "2026-11-24 20:00:00", "froze");
    let p = progress(&ev, t(NOW));
    assert_eq!((p.stage, p.clean_runs), (Stage::SeemsToWork, 0));
    assert!(p.ask.is_some_and(|a| a.long));
    for start in [
        "2026-11-25 20:00:00",
        "2026-11-25 22:00:00",
        "2026-11-26 09:00:00",
    ] {
        say(&mut ev, start, "fine");
    }
    let p = progress(&ev, t(NOW));
    assert_eq!((p.stage, p.clean_runs), (Stage::WorksWithFix, 3));
}

/// When a game closes, the question comes up only while it can change something: a fix being tested,
/// or trouble lately. A game that works is left alone.
#[test]
fn the_question_on_closing_is_only_for_games_in_doubt() {
    // Testing a fix: yes, and once answered, no more.
    let mut ev = with_fix(halo(), "2026-11-25 19:00:00");
    ev.sessions.push(session("2026-11-25 20:00:00", 25));
    assert!(progress(&ev, t(NOW)).ask_on_close);
    say(&mut ev, "2026-11-25 20:00:00", "fine");
    assert!(!progress(&ev, t(NOW)).ask_on_close);
    // The fix is confirmed: the next start isn't asked about on closing.
    ev.sessions.push(session("2026-11-25 20:40:00", 60));
    ev.sessions.push(session("2026-11-25 22:00:00", 60));
    let p = progress(&ev, t(NOW));
    assert_eq!(p.stage, Stage::WorksWithFix);
    assert!(!p.ask_on_close);
    // While it's being played there's nothing to ask yet.
    let mut playing = session("2026-11-26 09:00:00", 0);
    playing.end = None;
    ev.sessions.push(playing);
    assert!(!progress(&ev, t(NOW)).ask_on_close);
    // No trouble and nothing being tested: never.
    let one = session("2026-11-25 20:00:00", 25);
    let quiet = Evidence {
        app_id: one.app_id.clone(),
        sessions: vec![one],
        ..Default::default()
    };
    assert!(!progress(&quiet, t(NOW)).ask_on_close);
}

/// It crashed, then ran without a crash and with nothing changed: asked about a few times, since a
/// frozen picture leaves nothing in the logs, then left alone.
#[test]
fn after_a_crash_the_next_few_starts_are_asked_about() {
    let first = session("2026-11-24 20:00:00", 25);
    let mut ev = Evidence {
        app_id: first.app_id.clone(),
        sessions: vec![first],
        ..Default::default()
    };
    say(&mut ev, "2026-11-24 20:00:00", "crash");
    for (n, start) in [
        "2026-11-25 10:00:00",
        "2026-11-25 12:00:00",
        "2026-11-25 14:00:00",
        "2026-11-25 16:00:00",
    ]
    .iter()
    .enumerate()
    {
        ev.sessions.push(session(start, 60));
        assert_eq!(progress(&ev, t(NOW)).ask_on_close, n < 3, "start {n}");
    }
}

/// A fix tried without any crash before it (for stutter, say): its longer starts are asked about,
/// the ones from before it aren't.
#[test]
fn a_change_without_a_crash_before_it_is_asked_about_too() {
    let before = session("2026-11-25 10:00:00", 25);
    let quiet = Evidence {
        app_id: before.app_id.clone(),
        sessions: vec![before],
        ..Default::default()
    };
    let mut ev = with_fix(quiet, "2026-11-25 19:00:00");
    assert!(progress(&ev, t(NOW)).ask.is_none());
    ev.sessions.push(session("2026-11-25 20:00:00", 25));
    let p = progress(&ev, t(NOW));
    assert!(p.ask_on_close && p.ask.is_some_and(|a| a.start == "2026-11-25T20:00:00"));
}
