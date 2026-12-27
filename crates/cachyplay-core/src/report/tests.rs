// SPDX-License-Identifier: GPL-3.0-or-later

#[test]
fn driver_timeline_points_at_the_update_before_the_first_crash() {
    use crate::crashmatch::{CrashEvent, GpuFault, Session};
    let t = |x: &str| crate::clock::parse(x, "%Y-%m-%d %H:%M").unwrap();
    let ev = crate::advice::Evidence {
        app_id: "1240440".into(),
        game_name: "Halo Infinite".into(),
        events: vec![CrashEvent {
            at: t("2026-11-25 16:53"),
            app_id: Some("1240440".into()),
            faults: vec![GpuFault::default()],
        }],
        driver_updates: vec![crate::evidence::DriverUpdate {
            at: t("2026-11-21 12:00"),
            package: "nvidia-utils".into(),
            from: "620.70.06-1".into(),
            to: "620.73.04-1".into(),
        }],
        sessions: vec![Session {
            app_id: "1240440".into(),
            start: t("2026-11-07 16:06"),
            end: Some(t("2026-11-07 16:14")),
            source: "Steam",
            through: String::new(),
            tool: None,
            settings: vec![],
            args: vec![],
        }],
        ..Default::default()
    };
    let line = driver_timeline(&ev).unwrap();
    assert_eq!(line, "Driver timeline: Halo Infinite's first graphics crash came 4 days after nvidia-utils 620.70.06-1 → 620.73.04-1 was installed (Nov 21).");
    // A kernel-module rebuild just before the first crash is the closest change, so it's named.
    let mut rebuild = ev.clone();
    rebuild.driver_updates = vec![crate::evidence::DriverUpdate {
        at: t("2026-11-25 07:48"),
        package: "linux-cachyos-nvidia-open".into(),
        from: "7.3.6-1".into(),
        to: "7.3.6-2".into(),
    }];
    let line = driver_timeline(&rebuild).unwrap();
    assert!(line.contains("linux-cachyos-nvidia-open 7.3.6-1 → 7.3.6-2 was installed (Nov 25), the kernel's NVIDIA module"), "{line}");
    // A game first played after the update: nothing to compare with.
    let mut new_game = ev.clone();
    new_game.sessions.clear();
    assert!(driver_timeline(&new_game).is_none());
}

#[test]
fn lists_every_graphics_package() {
    let q = "firefox 140-1\nlib32-vulkan-radeon 3:26.3.1-5\nvulkan-mesa-implicit-layers 3:26.3.1-5\nlib32-nvidia-utils 620.73.04-1\nnvidia-settings 620.73.04-1\nlinux-cachyos-headers 7.3.6-2\nproton-cachyos-slr 1:11.0-1\nsteam 1.0.0.85-3\nobs-vkcapture 1.5-1\n";
    let p = gaming_packages(q);
    for want in [
        "lib32-vulkan-radeon",
        "vulkan-mesa-implicit-layers",
        "lib32-nvidia-utils",
        "nvidia-settings",
        "proton-cachyos-slr",
        "steam 1.0.0.85-3",
        "obs-vkcapture",
    ] {
        assert!(
            p.iter().any(|l| l.starts_with(want)),
            "{want} missing from {p:?}"
        );
    }
    assert!(!p
        .iter()
        .any(|l| l.starts_with("firefox") || l.starts_with("linux-cachyos-headers")));
}

#[test]
fn explains_a_usb_device_that_never_starts() {
    let log = "2026-11-25T07:50:57-08:00 cachyos kernel: usb 8-6: device not accepting address 6, error -71\n2026-11-25T07:51:08-08:00 cachyos kernel: usb usb8-port6: unable to enumerate USB device\n";
    let h = hardware_hints(log);
    assert_eq!(h.len(), 1, "{h:?}");
    assert!(h[0].starts_with("A USB device on port 8-6 doesn't start"));
    assert!(hardware_hints("nothing here").is_empty());
}

use super::*;
use crate::testutil::FakeSteam;

#[test]
fn real_log_is_scrubbed_and_firewall_lines_dropped() {
    let log = include_str!("../../tests/fixtures/kernel-warnings-short.log");
    let clean = redact_patterns(&drop_noise(log));
    assert!(!clean.contains("UFW"), "firewall lines removed");
    assert!(!clean.contains("02:00:5e"), "MAC removed");
    assert!(!clean.contains("192.168.1.50") && !clean.contains("203.0.113.7"));
    assert!(!clean.contains("GPU-00000000"), "GPU UUID removed");
    assert!(clean.contains("GPU-<id>"));
    // Versions that look like addresses are kept; real identifiers are hidden.
    let t = redact_patterns("\"steam 1.0.0.85-3\"\nconformanceVersion = 1.4.3.0\nserver 192.168.1.20 up\ndeviceUUID         = df5ac9e6-eac4-feb8-506c-c5f52cb98b0d\ndriverUUID = 9e20a2ff-3e91-5184-8cb2-81aca6a96652\nMoonSweepers.exe -force-d3d11 +connect_lobby 109775243962158414\", ProcID 1");
    assert!(t.contains("steam 1.0.0.85-3"), "{t}");
    assert!(t.contains("conformanceVersion = 1.4.3.0"), "{t}");
    assert!(t.contains("server <ip> up"), "{t}");
    assert!(t.contains("deviceUUID         = <id>"), "{t}");
    assert!(
        t.contains("driverUUID = 9e20a2ff"),
        "driver IDs are the same on every PC: {t}"
    );
    assert!(t.contains("+connect_lobby <lobby>"), "{t}");
    assert!(
        clean.contains("Xid (PCI:0000:02:00): 109"),
        "crash lines kept"
    );
    assert!(clean.contains("620.73.04"), "driver version kept");
    assert!(clean.contains("12:11:26"), "times kept");
    assert_eq!(clean.lines().filter(|l| l.contains("Xid")).count(), 7);
    assert!(redact_patterns("addr fe80::3cc:177e:6db:b541 x").contains("<ip>"));
    // Version numbers are not IP addresses.
    for v in [
        "shellcheck-py==0.11.0.1",
        "pip install foo>=1.2.3.4",
        "v1.2.3.4",
        "lib@2.0.0.1",
        "mesa-25.1.0.1",
        "proton_9.0.1.2",
        "version: 10.0.0.1",
    ] {
        assert_eq!(redact_patterns(v), v, "{v}");
    }
    assert_eq!(redact_patterns("from 10.0.0.1 port"), "from <ip> port");
    assert_eq!(redact_patterns("IP=192.168.1.20"), "IP=<ip>");
    assert_eq!(
        redact_patterns("IP 0.0.0.0:0 and 1.4.357"),
        "IP 0.0.0.0:0 and 1.4.357"
    );
}

#[test]
fn vulkan_device_section_is_kept() {
    let summary = "Instance Layers: count = 2\nVK_LAYER_AFMF   afmf\nVK_LAYER_MAKO_render  mako\n\nDevices:\n========\nGPU0:\n\tdeviceName = NVIDIA GeForce RTX 5090\n\tdriverName = NVIDIA\nGPU1:\n\tdeviceName = AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)\n";
    let d = vulkan_devices(summary);
    assert!(
        d.iter().any(|l| l.contains("RTX 5090")) && d.iter().any(|l| l.contains("RADV")),
        "{d:?}"
    );
    assert_eq!(
        vulkan_layers(summary),
        vec!["VK_LAYER_AFMF", "VK_LAYER_MAKO_render"]
    );
}

#[test]
fn file_name_format() {
    let t = crate::clock::local(crate::clock::at(2026, 11, 21, 21, 52, 4)).unwrap();
    assert_eq!(
        file_name(Some("1240440"), &t),
        "cachyplay-bug-1240440-2026-11-21_21-52-04.zip"
    );
    assert_eq!(file_name(None, &t), "cachyplay-bug-2026-11-21_21-52-04.zip");
}

#[test]
fn redacts_personal_details() {
    let f = FakeSteam::new();
    let ctx = f.ctx();
    let r = Redactor::new(&f.paths(), Some(&ctx));
    let home = f.home().display().to_string();
    let out = r.apply(&format!(
        "{home}/x userdata/22202/config id 76561197960287930 by Tester\nGITHUB_TOKEN=abc\nok=1\n"
    ));
    assert_eq!(
        out,
        "~/x userdata/<account>/config id <steamid> by <persona>\nGITHUB_TOKEN=<secret>\nok=1\n"
    );
    // Windows-style paths in Proton logs, tokens, and network addresses.
    let win = home.replace('/', "\\");
    let out = r.apply(&format!("Z:{win}\\Games\\x.exe {win}\\y ghp_abcdefghijklmnopqrstuvwxyz0123 Authorization: Bearer abcdefghijklmnop1234 10.1.2.3 aa:bb:cc:dd:ee:ff\n"));
    assert_eq!(
        out,
        "~\\Games\\x.exe ~\\y <secret> Authorization: Bearer <secret> <ip> <mac>\n"
    );
    // Game and app ids are never touched, only 17-digit Steam account ids.
    assert_eq!(
        r.apply("AppID 1240440 and 76561197960287930"),
        "AppID 1240440 and <steamid>"
    );
}

#[test]
fn reports_start_with_the_standard_header_and_your_words() {
    let f = FakeSteam::new();
    let ctx = f.ctx();
    let note = UserNote {
        summary: "Halo freezes online".into(),
        description: format!("It froze at {}/x after 5 min", f.home().display()),
        ..Default::default()
    };
    let r = create_with(&f.paths(), Some(&ctx), None, Some(&note)).unwrap();
    for key in [
        "App: CachyPlay",
        "Version:",
        "Channel:",
        "Install type:",
        "Distro:",
        "Desktop:",
        "Session:",
        "Kernel:",
    ] {
        assert!(r.text.contains(key), "missing {key} in:\n{}", r.text);
    }
    assert!(r.text.contains("**Halo freezes online**"));
    assert!(
        r.text.contains("It froze at ~/x"),
        "your words are redacted too: {}",
        r.text
    );
    let header = header_text(&f.paths());
    assert!(header.starts_with("App: CachyPlay\nVersion: "));
}

#[test]
fn creates_zip_on_desktop() {
    let f = FakeSteam::new();
    let ctx = f.ctx();
    let game = ctx.steam.find_game("1240440").unwrap();
    fs::write(
        f.home().join("steam-1240440.log"),
        "err:module:import_dll Library d3dcompiler_47.dll not found\n",
    )
    .unwrap();
    let a = create(&f.paths(), Some(&ctx), Some(&game)).unwrap();
    let b = create(&f.paths(), Some(&ctx), Some(&game)).unwrap();
    assert_ne!(a.path, b.path, "two reports never share a name");
    let general = create(&f.paths(), Some(&ctx), None).unwrap();
    let saved = saved_reports(&f.paths());
    assert_eq!(saved.len(), 3);
    assert!(
        saved
            .iter()
            .filter(|r| r.app_id.as_deref() == Some("1240440"))
            .count()
            == 2
    );
    assert!(saved
        .iter()
        .any(|r| r.app_id.is_none() && r.path == general.path.display().to_string()));
    assert_eq!(saved[0].created.len(), 19, "{:?}", saved[0]);
    assert_eq!(a.path.parent().unwrap(), f.home().join("Desktop"));
    let mut z = zip::ZipArchive::new(fs::File::open(&a.path).unwrap()).unwrap();
    let names: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    assert!(
        names.iter().any(|n| n.ends_with("00-summary.md")),
        "{names:?}"
    );
    let mut summary = String::new();
    let summary_name = names
        .iter()
        .find(|n| n.ends_with("00-summary.md"))
        .unwrap()
        .clone();
    std::io::Read::read_to_string(&mut z.by_name(&summary_name).unwrap(), &mut summary).unwrap();
    assert!(summary.contains("missing_dll"), "{summary}");
    assert!(!summary.contains(&f.home().display().to_string()));
}

#[test]
fn settings_are_listed_one_by_one_and_quoted_when_they_have_spaces() {
    assert_eq!(super::and_list(&["`A=1`".into()]), "`A=1`");
    assert_eq!(
        super::and_list(&["a".into(), "b".into(), "c".into()]),
        "a, b and c"
    );
}

#[test]
fn reports_say_how_cachyplay_runs_the_game_and_what_the_pc_has() {
    let f = FakeSteam::new();
    let root = f.steam_root();
    // GE-Proton installed, and Halo set to CachyPlay in Steam's Compatibility menu.
    let ge = root.join("compatibilitytools.d/GE-Proton11-16");
    fs::create_dir_all(&ge).unwrap();
    fs::write(
        ge.join("compatibilitytool.vdf"),
        "\"compatibilitytools\"\n{\n\t\"compat_tools\"\n\t{\n\t\t\"GE-Proton11-16\"\n\t\t{\n\t\t\t\"install_path\" \".\"\n\t\t\t\"display_name\" \"GE-Proton11-16\"\n\t\t}\n\t}\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("config/config.vdf"),
        "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"CompatToolMapping\"\n\t\t\t\t{\n\t\t\t\t\t\"0\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"GE-Proton11-16\"\n\t\t\t\t\t}\n\t\t\t\t\t\"1240440\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"name\"\t\t\"cachyplay\"\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n",
    )
    .unwrap();
    let ctx = f.ctx();
    crate::compattool::choose(&f.paths(), "1240440", "GE-Proton11-16").unwrap();
    crate::live::enqueue(
        &f.paths(),
        crate::live::Action::Disable {
            app_id: "1240440".into(),
        },
    )
    .unwrap();
    let game = ctx.steam.find_game("1240440").unwrap();
    let r = create(&f.paths(), Some(&ctx), Some(&game)).unwrap();
    let text = &r.text;
    assert!(
        text.contains("Runs with: CachyPlay (Steam compatibility tool), running GE-Proton"),
        "{text}"
    );
    assert!(!text.contains("forced in Steam: cachyplay"), "{text}");
    assert!(
        text.contains("CachyPlay is on as the Steam compatibility tool"),
        "{text}"
    );
    assert!(text.contains("## This PC"), "{text}");
    assert!(
        text.contains("- Protons installed: ") && text.contains("GE-Proton"),
        "{text}"
    );
    assert!(
        text.contains("- Steam's default Proton: GE-Proton"),
        "{text}"
    );
    assert!(text.contains("- Newest GE-Proton online: "), "{text}");
    assert!(
        text.contains("Steam compatibility tool (experimental) off"),
        "{text}"
    );
    // Settings are split by semicolons, so a note inside one doesn't break the list.
    assert!(text.contains("; turn on for new games "), "{text}");
    // When it was made comes right under the title.
    assert!(
        text.starts_with("# CachyPlay bug report\n\nCreated: "),
        "{text}"
    );
    assert!(
        text.contains("- Waiting for Steam to close: Turn CachyPlay off for Halo Infinite"),
        "{text}"
    );
    // On, never started through CachyPlay: not "still running, or hung". (The word "hung" itself
    // can appear: the report includes the PC's real kernel log, and an Xid 109 is explained as
    // "the game's graphics work hung".)
    assert!(!text.contains("still running, or hung"), "{text}");
    assert!(!text.contains("may still be running"), "{text}");
}

/// Games that have nothing to do with the problem are labelled unless the person chooses to name
/// them; the reported game, and tools like Proton, keep their names.
#[test]
fn other_games_are_labelled_unless_chosen() {
    let f = FakeSteam::new();
    let ctx = f.ctx();
    let text = "Halo Infinite crashed. Dota 2 ran fine. Proton Experimental was used. machine 6f1e2a3b-1111-2222-3333-444455556666 serial: ABC123XYZ";
    let hidden = Redactor::with_choices(&f.paths(), Some(&ctx), &["1240440"], &UserNote::default())
        .apply(text);
    assert!(hidden.contains("Halo Infinite crashed"), "{hidden}");
    assert!(
        !hidden.contains("Dota 2") && hidden.contains("another game ("),
        "{hidden}"
    );
    assert!(hidden.contains("Proton Experimental"), "{hidden}");
    assert!(
        !hidden.contains("6f1e2a3b") && !hidden.contains("ABC123XYZ"),
        "{hidden}"
    );
    let named = UserNote {
        other_games: true,
        ..Default::default()
    };
    let shown = Redactor::with_choices(&f.paths(), Some(&ctx), &["1240440"], &named).apply(text);
    assert!(shown.contains("Dota 2 ran fine"), "{shown}");
}
