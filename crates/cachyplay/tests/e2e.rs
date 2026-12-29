// SPDX-License-Identifier: GPL-3.0-or-later
//! End-to-end tests: the real `cachyplay` binary against a fake home with a fake Steam install.

use cachyplay_core::testutil::FakeSteam;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_cachyplay");

/// Tests run in parallel, but the speed check must run alone. Every start writes its record
/// safely (written, then flushed to disk), and on a shared CI machine a flush waits behind
/// everything the other tests are writing at that moment: 40–150 ms each when the disk is busy,
/// four per start. That measures the other tests, not CachyPlay. Every test takes a shared turn;
/// the speed check takes the only one.
static TURN: std::sync::RwLock<()> = std::sync::RwLock::new(());

fn shared_turn() -> std::sync::RwLockReadGuard<'static, ()> {
    TURN.read().unwrap_or_else(|e| e.into_inner())
}

fn alone() -> std::sync::RwLockWriteGuard<'static, ()> {
    TURN.write().unwrap_or_else(|e| e.into_inner())
}

/// Run a program this test just copied or wrote. Tests run in parallel, and for an instant a
/// process another test is starting can still hold the new file open for writing; Linux then
/// refuses to run it ("Text file busy"). Wait a moment and try again in that case only.
trait RunFresh {
    fn output_fresh(&mut self) -> std::io::Result<Output>;
}

impl RunFresh for Command {
    fn output_fresh(&mut self) -> std::io::Result<Output> {
        for _ in 0..50 {
            match self.output() {
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                other => return other,
            }
        }
        self.output()
    }
}

fn cmd(f: &FakeSteam, args: &[&str]) -> Command {
    let mut c = Command::new(BIN);
    c.args(args)
        .env_clear()
        // The same time zone as the test, so "yesterday" means the same day to both.
        .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
        .env("HOME", f.home())
        .env(cachyplay_core::os::TEST_OS_RELEASE, f.os_release())
        .env("PATH", "/usr/bin:/bin")
        .env("CACHYPLAY_PROC_ROOT", f.home().join("proc"))
        .env("CACHYPLAY_NO_NOTIFY", "1");
    c
}

fn ok(o: Output) -> String {
    let s = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(
        o.status.success(),
        "stdout:\n{s}\nstderr:\n{}",
        String::from_utf8_lossy(&o.stderr)
    );
    s
}

fn launch_options(f: &FakeSteam) -> String {
    let text = fs::read_to_string(f.localconfig()).unwrap();
    let doc = cachyplay_core::vdf::Doc::parse(&text).unwrap();
    let mut p = cachyplay_core::steam::APPS_PATH.to_vec();
    p.extend(["1240440", "LaunchOptions"]);
    doc.get_str(&p).unwrap_or("").to_string()
}

/// A stand-in for the game: records its arguments and one env var, exits with $EXIT.
fn fake_game(dir: &Path) -> PathBuf {
    let p = dir.join("fake-game");
    fs::write(&p, "#!/bin/sh\necho \"args:$*\" > \"$OUT\"\necho \"nvapi:${PROTON_ENABLE_NVAPI:-unset}\" >> \"$OUT\"\nexit ${EXIT:-0}\n").unwrap();
    fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// The crash test data was written on 23 November 2026, and CachyPlay only looks back 30 days: a
/// copy moved to yesterday keeps these tests from ageing out.
fn recent(text: &str) -> String {
    let y = cachyplay_core::clock::now_local() - cachyplay_core::clock::days(1);
    text.replace("2026-11-23", &y.strftime("%Y-%m-%d").to_string())
        .replace("Nov 23", &y.strftime("%b %e").to_string())
}

/// The short kernel log fixture, moved to yesterday (see [`recent`]).
fn recent_kernel_log(f: &FakeSteam) -> String {
    let text = include_str!("../../cachyplay-core/tests/fixtures/kernel-warnings-short.log");
    let p = f.home().join("kernel-warnings-recent.log");
    fs::write(&p, recent(text)).unwrap();
    p.to_string_lossy().into_owned()
}

/// Run a launch-options string the way Steam does: substitute %command%, run through sh.
fn steam_launch(
    f: &FakeSteam,
    options: &str,
    game: &Path,
    extra_env: &[(&str, &str)],
) -> (i32, String) {
    let out = f.home().join("game-output");
    let _ = fs::remove_file(&out);
    let line = options.replace("%command%", &game.display().to_string());
    let mut c = Command::new("sh");
    c.arg("-c")
        .arg(&line)
        .env_clear()
        // The same time zone as the test, so "yesterday" means the same day to both.
        .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
        .env("HOME", f.home())
        .env(cachyplay_core::os::TEST_OS_RELEASE, f.os_release())
        .env("PATH", "/usr/bin:/bin")
        .env("OUT", &out)
        .env("SteamAppId", "1240440")
        .env("CACHYPLAY_NO_NOTIFY", "1");
    for (k, v) in extra_env {
        c.env(k, v);
    }
    let status = c.status().unwrap();
    (
        status.code().unwrap_or(-1),
        fs::read_to_string(&out).unwrap_or_default(),
    )
}

#[test]
fn full_lifecycle() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let original = fs::read_to_string(f.localconfig()).unwrap();

    let list = ok(cmd(&f, &["list"]).output().unwrap());
    assert!(
        list.contains("Halo Infinite") && list.contains("fix available"),
        "{list}"
    );
    assert!(!list.contains("Proton Experimental"), "tools are hidden");

    // Not installed (running from the build folder): refuses to touch games.
    let o = cmd(&f, &["apply", "1240440"]).output().unwrap();
    assert!(!o.status.success());
    assert!(String::from_utf8_lossy(&o.stderr).contains("not an installed location"));
    assert_eq!(fs::read_to_string(f.localconfig()).unwrap(), original);

    // Steam running: refuses.
    f.start_steam();
    let o = cmd(&f, &["apply", "1240440"])
        .env("CACHYPLAY_DEV", "1")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&o.stderr).contains("Steam is running"));
    fs::remove_dir_all(f.home().join("proc/4242")).unwrap();

    ok(cmd(&f, &["apply", "1240440"])
        .env("CACHYPLAY_DEV", "1")
        .output()
        .unwrap());
    let lo = launch_options(&f);
    assert!(lo.ends_with("%command% -nosplash"), "{lo}");

    // Launch through the string Steam would run: goes through the wrapper, keeps -nosplash.
    let game = fake_game(f.home());
    let (code, out) = steam_launch(&f, &lo, &game, &[("EXIT", "0")]);
    assert_eq!(code, 0);
    assert!(out.contains("args:-nosplash"), "{out}");
    let launches: Vec<_> = fs::read_dir(f.home().join(".local/state/cachyplay/launches"))
        .unwrap()
        .collect();
    assert_eq!(launches.len(), 1, "launch was recorded by the wrapper");

    // Exit codes pass through to Steam.
    let (code, _) = steam_launch(&f, &lo, &game, &[("EXIT", "3")]);
    assert_eq!(code, 3);

    // FAIL OPEN 1: an internal panic still launches the game.
    let (code, out) = steam_launch(&f, &lo, &game, &[("CACHYPLAY_TEST_PANIC", "1")]);
    assert_eq!(code, 0);
    assert!(out.contains("args:-nosplash"), "{out}");

    // FAIL OPEN 2: binary gone (package removed without restoring): the game still launches.
    let gone = lo.replace(BIN, "/nonexistent/cachyplay");
    assert_ne!(gone, lo);
    let (code, out) = steam_launch(&f, &gone, &game, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("args:-nosplash"), "{out}");

    // Status and report.
    let st = ok(cmd(&f, &["status", "1240440"]).output().unwrap());
    assert!(
        st.contains("CachyPlay:        on") && st.contains("NOT YET TESTED"),
        "{st}"
    );
    let rep = ok(cmd(&f, &["report", "1240440"]).output().unwrap());
    assert!(rep.contains("cachyplay-bug-1240440-"), "{rep}");
    let desktop: Vec<_> = fs::read_dir(f.home().join("Desktop"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(desktop.len(), 1);

    // Restore-all dry run changes nothing; real restore is byte-identical to the original.
    let before = fs::read_to_string(f.localconfig()).unwrap();
    ok(cmd(&f, &["restore-all", "--dry-run"]).output().unwrap());
    assert_eq!(fs::read_to_string(f.localconfig()).unwrap(), before);
    ok(cmd(&f, &["restore-all"]).output().unwrap());
    assert_eq!(fs::read_to_string(f.localconfig()).unwrap(), original);
}

#[test]
fn install_then_uninstall() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let dl = f.home().join("Downloads/cachyplay");
    fs::create_dir_all(dl.parent().unwrap()).unwrap();
    fs::copy(BIN, &dl).unwrap();
    let original = fs::read_to_string(f.localconfig()).unwrap();

    let out = ok(Command::new(&dl)
        .args(["install"])
        .env_clear()
        // The same time zone as the test, so "yesterday" means the same day to both.
        .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
        .env("HOME", f.home())
        .env(cachyplay_core::os::TEST_OS_RELEASE, f.os_release())
        .env("PATH", "/usr/bin:/bin")
        .output_fresh()
        .unwrap());
    assert!(out.contains(".local/bin/cachyplay"), "{out}");
    let installed = f.home().join(".local/bin/cachyplay");
    assert!(installed.exists());

    // The installed copy is accepted without CACHYPLAY_DEV and writes its own path into Steam.
    let run = |args: &[&str]| {
        Command::new(&installed)
            .args(args)
            .env_clear()
            // The same time zone as the test, so "yesterday" means the same day to both.
            .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
            .env("HOME", f.home())
            .env(cachyplay_core::os::TEST_OS_RELEASE, f.os_release())
            .env("PATH", "/usr/bin:/bin")
            .env("CACHYPLAY_PROC_ROOT", f.home().join("proc"))
            .output_fresh()
            .unwrap()
    };
    ok(run(&["apply", "1240440"]));
    assert!(launch_options(&f).contains(&format!("{} %command%", installed.display())));

    ok(run(&["uninstall", "--yes"]));
    assert_eq!(
        fs::read_to_string(f.localconfig()).unwrap(),
        original,
        "games restored on uninstall"
    );
    assert!(!installed.exists(), "binary removed");
}

#[test]
fn uninstall_works_without_steam_or_account() {
    let _turn = shared_turn();
    // Nothing was ever turned on, and Steam isn't even there: uninstall must still succeed.
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(BIN)
        .args(["uninstall", "--yes"])
        .env_clear()
        // The same time zone as the test, so "yesterday" means the same day to both.
        .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
        .env("HOME", dir.path())
        .env("PATH", "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn general_report_names_the_crashing_games() {
    let _turn = shared_turn();
    // Matt's real kernel log (identifiers replaced) plus Steam's game start/stop lines.
    let f = FakeSteam::new();
    let root = f.home().join(".local/share/Steam");
    fs::write(
        root.join("steamapps/appmanifest_5335510.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"5335510\"\n\t\"name\"\t\t\"Moon Sweepers\"\n\t\"installdir\"\t\t\"Moon Sweepers\"\n\t\"buildid\"\t\t\"20999001\"\n\t\"LastUpdated\"\t\t\"1763700000\"\n}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("steamapps/common/Moon Sweepers")).unwrap();
    // Unity log inside Moon Sweepers' Proton prefix.
    let unity = root.join("steamapps/compatdata/5335510/pfx/drive_c/users/steamuser/AppData/LocalLow/DragDrop Games/Moon Sweepers");
    fs::create_dir_all(&unity).unwrap();
    fs::write(unity.join("Player.log"), "Initialize engine version\n[graphics] vkQueuePresentKHR failed with error 'VK_SUBOPTIMAL_KHR'\nCrash!!!\n").unwrap();
    fs::create_dir_all(root.join("logs")).unwrap();
    fs::write(
        root.join("logs/console_log.txt"),
        recent("[2026-11-23 18:33:59] Game process added : AppID 5335510 \"x\", ProcID 235300, IP 0.0.0.0:0\n\
         [2026-11-23 18:36:00] Game process removed: AppID 5335510 \"x\", ProcID 235300\n\
         [2026-11-23 18:37:15] Game process added : AppID 1240440 \"x\", ProcID 236800, IP 0.0.0.0:0\n"),
    )
    .unwrap();
    let fixture = recent_kernel_log(&f);
    // Plus a display engine error (a monitor waking) after the last crash, with no program named.
    let log = f.home().join("kernel.log");
    fs::write(
        &log,
        fs::read_to_string(fixture).unwrap()
            + &recent("Nov 23 19:00:00 <hostname> kernel: NVRM: Xid (PCI:0000:02:00): 56, pid='<unknown>', name=<unknown>, CMDre 00000001 00000080 00000000 00000005 00000000\n"),
    )
    .unwrap();

    let out = ok(cmd(&f, &["report"])
        .env("CACHYPLAY_KERNEL_LOG_FILE", log.as_os_str())
        .output()
        .unwrap());
    // Halo crashed most recently, so the general report is filed under Halo automatically.
    assert!(out.contains("cachyplay-bug-1240440-"), "{out}");
    let zip_path = fs::read_dir(f.home().join("Desktop"))
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    let mut z = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
    let mut read = |suffix: &str| {
        let name = (0..z.len())
            .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
            .find(|n| n.ends_with(suffix))
            .unwrap_or_else(|| panic!("no {suffix}"));
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name(&name).unwrap(), &mut s).unwrap();
        s
    };
    let summary = read("00-summary.md");
    assert!(
        summary.contains("**Game: Halo Infinite (AppID 1240440)** — picked automatically"),
        "{summary}"
    );
    assert!(summary.contains("18:40:28: Halo Infinite"), "{summary}");
    assert!(summary.contains("18:34:54: Moon Sweepers"), "{summary}");
    assert!(
        summary.contains("(+38s)"),
        "Xid 31 follows Xid 109 by 38 s: {summary}"
    );
    assert!(
        summary.contains("Several different games hit GPU driver errors"),
        "{summary}"
    );
    // The display error is listed on its own, not as a crash.
    let display = summary
        .find("## Display errors")
        .expect("display errors section");
    assert!(
        summary[display..].contains("19:00:00: NVIDIA Xid 56"),
        "{summary}"
    );
    assert!(!summary[..display].contains("Xid 56"), "{summary}");
    let halo_pos = summary.find("18:40:28").unwrap();
    let moon_pos = summary.find("18:34:54").unwrap();
    assert!(halo_pos < moon_pos, "newest first");
    let kernel = read("logs/kernel-warnings.log");
    assert!(
        !kernel.contains("UFW") && !kernel.contains("02:00:5e") && !kernel.contains("GPU-00000000"),
        "{kernel}"
    );
    assert!(read("logs/steam-game-sessions.log").contains("AppID 5335510"));

    // A report for Moon Sweepers itself includes its Unity log and the update date.
    ok(cmd(&f, &["report", "5335510"])
        .env("CACHYPLAY_KERNEL_LOG_FILE", log.as_os_str())
        .output()
        .unwrap());
    let moon_zip = fs::read_dir(f.home().join("Desktop"))
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.to_string_lossy().contains("5335510"))
        .unwrap();
    let mut z = zip::ZipArchive::new(fs::File::open(&moon_zip).unwrap()).unwrap();
    let names: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    assert!(
        names.iter().any(|n| n.ends_with("logs/unity-Player.log")),
        "{names:?}"
    );
    let sname = names
        .iter()
        .find(|n| n.ends_with("00-summary.md"))
        .unwrap()
        .clone();
    let mut s = String::new();
    std::io::Read::read_to_string(&mut z.by_name(&sname).unwrap(), &mut s).unwrap();
    assert!(s.contains("Game last updated by Steam"), "{s}");
    assert!(s.contains("Runs with: Proton"), "{s}");
    assert!(
        s.contains("unity_crash") && s.contains("vulkan_present"),
        "{s}"
    );
}

#[test]
fn suggests_and_applies_the_vulkan_addon_fix() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let root = f.home().join(".local/share/Steam");
    fs::write(
        root.join("steamapps/appmanifest_5335510.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"5335510\"\n\t\"name\"\t\t\"Moon Sweepers\"\n\t\"installdir\"\t\t\"Moon Sweepers\"\n\t\"buildid\"\t\t\"1\"\n}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("steamapps/common/Moon Sweepers")).unwrap();
    fs::create_dir_all(root.join("steamapps/compatdata/5335510/pfx")).unwrap();
    fs::create_dir_all(root.join("logs")).unwrap();
    fs::write(
        root.join("logs/console_log.txt"),
        recent(
            "[2026-11-23 18:33:59] Game process added : AppID 5335510 \"x\", ProcID 1\n\
         [2026-11-23 18:36:00] Game process removed: AppID 5335510 \"x\", ProcID 1\n\
         [2026-11-23 18:37:15] Game process added : AppID 1240440 \"x\", ProcID 2\n",
        ),
    )
    .unwrap();
    // An always-on third-party Vulkan add-on, like AFMF on Matt's PC.
    let layers = f.home().join(".local/share/vulkan/implicit_layer.d");
    fs::create_dir_all(&layers).unwrap();
    fs::write(
        layers.join("zz_test_framegen.json"),
        r#"{"file_format_version":"1.0.0","layer":{"name":"VK_LAYER_ZZTEST_framegen","description":"Test frame generation layer"}}"#,
    )
    .unwrap();
    let log = recent_kernel_log(&f);
    let run = |args: &[&str]| {
        cmd(&f, args)
            .env("CACHYPLAY_KERNEL_LOG_FILE", &log)
            .env("CACHYPLAY_DEV", "1")
            .output()
            .unwrap()
    };

    let out = ok(run(&["suggest", "5335510"]));
    assert!(
        out.contains("Turn off the extra Vulkan add-ons for this game"),
        "{out}"
    );
    assert!(
        out.contains("Halo Infinite") && out.contains("Moon Sweepers"),
        "{out}"
    );
    assert!(
        out.contains("cachyplay fix 5335510 disable_vulkan_layers"),
        "{out}"
    );

    // One click: CachyPlay is turned on for the game and the fix is stored.
    let out = ok(run(&["fix", "5335510", "disable_vulkan_layers"]));
    assert!(
        out.contains("Turned CachyPlay on for Moon Sweepers"),
        "{out}"
    );

    // A real launch through Steam's string now hides the add-on from the game.
    let text = fs::read_to_string(f.localconfig()).unwrap();
    let doc = cachyplay_core::vdf::Doc::parse(&text).unwrap();
    let mut p = cachyplay_core::steam::APPS_PATH.to_vec();
    p.extend(["5335510", "LaunchOptions"]);
    let lo = doc.get_str(&p).unwrap().to_string();
    let game = f.home().join("probe-game");
    fs::write(
        &game,
        "#!/bin/sh\necho \"layers:${VK_LOADER_LAYERS_DISABLE:-none}\" > \"$OUT\"\n",
    )
    .unwrap();
    fs::set_permissions(&game, fs::Permissions::from_mode(0o755)).unwrap();
    let out_file = f.home().join("probe-out");
    let status = Command::new("sh")
        .arg("-c")
        .arg(lo.replace("%command%", &game.display().to_string()))
        .env_clear()
        // The same time zone as the test, so "yesterday" means the same day to both.
        .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
        .env("HOME", f.home())
        .env(cachyplay_core::os::TEST_OS_RELEASE, f.os_release())
        .env("PATH", "/usr/bin:/bin")
        .env("OUT", &out_file)
        .env("SteamAppId", "5335510")
        .env("CACHYPLAY_NO_NOTIFY", "1")
        .status()
        .unwrap();
    assert!(status.success());
    let seen = fs::read_to_string(&out_file).unwrap();
    assert!(seen.contains("VK_LAYER_ZZTEST_framegen"), "{seen}");

    // The suggestion now shows as applied; undo removes it.
    assert!(ok(run(&["suggest", "5335510"])).contains("[applied"));
    assert!(ok(run(&["fix", "5335510", "disable_vulkan_layers", "--undo"])).contains("Undid"));
}

#[test]
fn uninstall_can_keep_the_settings_that_made_a_game_work() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let root = f.home().join(".local/share/Steam");
    fs::write(
        root.join("steamapps/appmanifest_5335510.acf"),
        "\"AppState\"\n{\n\t\"appid\"\t\t\"5335510\"\n\t\"name\"\t\t\"Moon Sweepers\"\n\t\"installdir\"\t\t\"Moon Sweepers\"\n\t\"buildid\"\t\t\"1\"\n}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("steamapps/common/Moon Sweepers")).unwrap();
    fs::create_dir_all(root.join("steamapps/compatdata/5335510/pfx")).unwrap();
    fs::create_dir_all(root.join("logs")).unwrap();
    fs::write(
        root.join("logs/console_log.txt"),
        recent(
            "[2026-11-23 18:33:59] Game process added : AppID 5335510 \"x\", ProcID 1\n\
         [2026-11-23 18:36:00] Game process removed: AppID 5335510 \"x\", ProcID 1\n\
         [2026-11-23 18:37:15] Game process added : AppID 1240440 \"x\", ProcID 2\n",
        ),
    )
    .unwrap();
    let layers = f.home().join(".local/share/vulkan/implicit_layer.d");
    fs::create_dir_all(&layers).unwrap();
    fs::write(
        layers.join("zz.json"),
        r#"{"layer":{"name":"VK_LAYER_ZZTEST_framegen","description":"Test frame generation"}}"#,
    )
    .unwrap();
    let log = recent_kernel_log(&f);
    let run = |args: &[&str]| {
        cmd(&f, args)
            .env("CACHYPLAY_KERNEL_LOG_FILE", &log)
            .env("CACHYPLAY_DEV", "1")
            .output()
            .unwrap()
    };

    ok(run(&["fix", "5335510", "disable_vulkan_layers"]));
    let shown = ok(run(&["settings", "--export"]));
    assert!(
        shown.contains("Moon Sweepers") && shown.contains("VK_LOADER_LAYERS_DISABLE="),
        "{shown}"
    );
    assert!(f
        .home()
        .join("Desktop/CachyPlay game settings.txt")
        .exists());

    let out = ok(run(&["uninstall", "--yes", "--keep-settings"]));
    assert!(out.contains("kept its settings in Steam"), "{out}");

    // Steam now has plain launch options: no CachyPlay, but the fix is still there.
    let text = fs::read_to_string(f.localconfig()).unwrap();
    let doc = cachyplay_core::vdf::Doc::parse(&text).unwrap();
    let mut p = cachyplay_core::steam::APPS_PATH.to_vec();
    p.extend(["5335510", "LaunchOptions"]);
    let lo = doc.get_str(&p).unwrap().to_string();
    assert!(!lo.contains("cachyplay"), "{lo}");
    assert!(
        lo.contains("VK_LOADER_LAYERS_DISABLE=") && lo.contains("VK_LAYER_ZZTEST_framegen"),
        "{lo}"
    );

    let game = f.home().join("probe-game");
    fs::write(
        &game,
        "#!/bin/sh\necho \"layers:${VK_LOADER_LAYERS_DISABLE:-none}\" > \"$OUT\"\n",
    )
    .unwrap();
    fs::set_permissions(&game, fs::Permissions::from_mode(0o755)).unwrap();
    let out_file = f.home().join("probe-out");
    let status = Command::new("sh")
        .arg("-c")
        .arg(lo.replace("%command%", &game.display().to_string()))
        .env_clear()
        // The same time zone as the test, so "yesterday" means the same day to both.
        .envs(std::env::var_os("TZ").map(|tz| ("TZ", tz)))
        .env("PATH", "/usr/bin:/bin")
        .env("OUT", &out_file)
        .status()
        .unwrap();
    assert!(status.success());
    assert!(fs::read_to_string(&out_file)
        .unwrap()
        .contains("VK_LAYER_ZZTEST_framegen"));
    // The copy on the Desktop survives the uninstall.
    assert!(f
        .home()
        .join("Desktop/CachyPlay game settings.txt")
        .exists());
}

#[test]
fn obs_capture_starts_the_game_through_obs_gamecapture() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    ok(cmd(&f, &["apply", "1240440"])
        .env("CACHYPLAY_DEV", "1")
        .output()
        .unwrap());
    let lo = launch_options(&f);
    let game = fake_game(f.home());

    // A PATH with only `sh`, so the real obs-gamecapture (if this PC has it) can't be found.
    let tools = f.home().join("tools");
    fs::create_dir_all(&tools).unwrap();
    std::os::unix::fs::symlink("/bin/sh", tools.join("sh")).unwrap();
    let bare = tools.display().to_string();

    // Turned on, but obs-gamecapture isn't installed: the game still starts normally.
    let o = ok(cmd(&f, &["obs", "1240440", "on"])
        .env("CACHYPLAY_DEV", "1")
        .env("PATH", &bare)
        .output()
        .unwrap());
    assert!(o.contains("isn't installed"), "{o}");
    let (code, out) = steam_launch(&f, &lo, &game, &[("PATH", &bare)]);
    assert_eq!(code, 0);
    assert!(out.contains("args:-nosplash"), "{out}");

    // A stand-in obs-gamecapture that leaves a mark and runs the game, like the real one.
    let bin = f.home().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let obs = bin.join("obs-gamecapture");
    fs::write(
        &obs,
        "#!/bin/sh\necho captured > \"$OUT.obs\"\nexport OBS_VKCAPTURE=1\nexec \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&obs, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{bare}", bin.display());
    let mark = f.home().join("game-output.obs");
    let (code, out) = steam_launch(&f, &lo, &game, &[("PATH", &path)]);
    assert_eq!(code, 0);
    assert!(out.contains("args:-nosplash"), "{out}");
    assert!(
        mark.exists(),
        "the game was started through obs-gamecapture"
    );

    // Kept when uninstalling with "keep settings".
    let s = ok(cmd(&f, &["settings"]).env("PATH", &path).output().unwrap());
    assert!(s.contains("obs-gamecapture %command% -nosplash"), "{s}");

    // Turned off: no longer wrapped.
    fs::remove_file(&mark).unwrap();
    ok(cmd(&f, &["obs", "1240440", "off"]).output().unwrap());
    steam_launch(&f, &lo, &game, &[("PATH", &path)]);
    assert!(!mark.exists());
}

#[test]
fn switches_a_games_proton_version_and_back() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let d = f
        .steam_root()
        .join("compatibilitytools.d/GE-Proton11-12-x86_64");
    fs::create_dir_all(&d).unwrap();
    fs::write(
        d.join("compatibilitytool.vdf"),
        "\"compatibilitytools\"\n{\n\t\"compat_tools\"\n\t{\n\t\t\"GE-Proton11-12\"\n\t\t{\n\t\t\t\"display_name\" \"GE-Proton11-12\"\n\t\t}\n\t}\n}\n",
    )
    .unwrap();
    // A save in the game's Windows files: switching backs it up first.
    let save = f.steam_root().join(
        "steamapps/compatdata/1240440/pfx/drive_c/users/steamuser/Saved Games/Halo/slot1.sav",
    );
    fs::create_dir_all(save.parent().unwrap()).unwrap();
    fs::write(&save, "progress").unwrap();
    let list = ok(cmd(&f, &["proton", "1240440"]).output().unwrap());
    assert!(
        list.contains("Steam's default") && list.contains("GE-Proton11-12"),
        "{list}"
    );
    let o = ok(cmd(&f, &["proton", "1240440", "GE-Proton11-12"])
        .output()
        .unwrap());
    assert!(o.contains("now uses GE-Proton11-12"), "{o}");
    let backups: Vec<_> =
        fs::read_dir(f.home().join(".local/share/cachyplay/save-backups/1240440"))
            .expect("a save backup was made before switching")
            .flatten()
            .collect();
    assert_eq!(backups.len(), 1);
    let cfg = fs::read_to_string(f.steam_root().join("config/config.vdf")).unwrap();
    assert!(
        cfg.contains("\"CompatToolMapping\"") && cfg.contains("\"GE-Proton11-12\""),
        "{cfg}"
    );

    // Steam open: refused, nothing changed.
    f.start_steam();
    let o = cmd(&f, &["proton", "1240440", "undo"]).output().unwrap();
    assert!(!o.status.success());
    fs::remove_dir_all(f.home().join("proc/4242")).unwrap();

    let o = ok(cmd(&f, &["proton", "1240440", "undo"]).output().unwrap());
    assert!(o.contains("back on Steam's default"), "{o}");
}

#[test]
fn launch_helper_is_fast_and_always_lets_the_game_start() {
    let _turn = alone();
    let f = FakeSteam::new();
    ok(cmd(&f, &["apply", "1240440"])
        .env("CACHYPLAY_DEV", "1")
        .output()
        .unwrap());
    let lo = launch_options(&f);
    let game = fake_game(f.home());

    // Overhead: starting through CachyPlay adds well under a quarter second (debug build).
    // Runs alone (see TURN). One start first, untimed: the first run of a freshly built program
    // also measures the disk. Then the middle of five timed starts, so one start slowed by the
    // machine doesn't decide it. Anything CachyPlay itself does slowly slows every start, so it
    // still fails here.
    assert_eq!(steam_launch(&f, &lo, &game, &[]).0, 0);
    let mut times: Vec<std::time::Duration> = (0..5)
        .map(|_| {
            let t = std::time::Instant::now();
            assert_eq!(steam_launch(&f, &lo, &game, &[]).0, 0);
            t.elapsed()
        })
        .collect();
    times.sort();
    let per_launch = times[2];
    assert!(
        per_launch < std::time::Duration::from_millis(250),
        "{per_launch:?} per launch (all five: {times:?})"
    );

    // A record is written when the game starts, and finished when it closes.
    let launches = f.home().join(".local/state/cachyplay/launches");
    let newest = fs::read_dir(&launches)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .max()
        .unwrap();
    let rec = fs::read_to_string(&newest).unwrap();
    assert!(rec.contains("\"running\": false"), "{rec}");

    // Broken CachyPlay files never stop the game.
    let fixes = f.home().join(".local/share/cachyplay/fixes");
    fs::create_dir_all(&fixes).unwrap();
    fs::write(fixes.join("1240440.json"), "{ not json").unwrap();
    let (code, out) = steam_launch(&f, &lo, &game, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("args:"), "{out}");

    // Unwritable state folder: the game still starts.
    let state = f.home().join(".local/state/cachyplay");
    fs::set_permissions(&state, fs::Permissions::from_mode(0o500)).unwrap();
    let (code, out) = steam_launch(&f, &lo, &game, &[]);
    fs::set_permissions(&state, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(code, 0);
    assert!(out.contains("args:"), "{out}");

    // CachyPlay deleted: Steam's launch line falls back to starting the game directly.
    let bin = lo
        .split('\'')
        .nth(2)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let lo_missing = lo.replace(&bin, "/nonexistent/cachyplay");
    let (code, out) = steam_launch(&f, &lo_missing, &game, &[]);
    assert_eq!(code, 0);
    assert!(out.contains("args:"), "{out}");
}

#[test]
fn resets_a_games_windows_files_and_puts_them_back() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let prefix = f
        .home()
        .join(".local/share/Steam/steamapps/compatdata/1240440");
    fs::create_dir_all(prefix.join("pfx/drive_c/users/steamuser/Saved Games")).unwrap();
    fs::write(
        prefix.join("pfx/drive_c/users/steamuser/Saved Games/save.dat"),
        "progress",
    )
    .unwrap();
    let o = ok(cmd(&f, &["reset-prefix", "1240440"]).output().unwrap());
    assert!(o.contains("Set Halo Infinite's Windows files aside"), "{o}");
    assert!(!prefix.exists(), "Steam will make a fresh one");
    // Steam makes a fresh prefix on the next start.
    fs::create_dir_all(prefix.join("pfx")).unwrap();
    ok(cmd(&f, &["reset-prefix", "1240440", "--undo"])
        .output()
        .unwrap());
    assert_eq!(
        fs::read_to_string(prefix.join("pfx/drive_c/users/steamuser/Saved Games/save.dat"))
            .unwrap(),
        "progress",
        "the old files, saves included, are back"
    );
    // Nothing was deleted: the fresh one was kept too.
    let kept: Vec<String> = fs::read_dir(prefix.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        kept.iter()
            .any(|n| n.starts_with("1240440.cachyplay-fresh-")),
        "{kept:?}"
    );
}

#[test]
fn one_start_fixes_come_off_when_the_start_begins() {
    let _turn = shared_turn();
    // The detailed Proton log is for one start. It used to come off only when the game ended, so
    // it stayed on whenever Steam stopped the game first.
    let f = FakeSteam::new();
    let fixes_dir = f.home().join(".local/share/cachyplay/fixes");
    fs::create_dir_all(&fixes_dir).unwrap();
    fs::write(
        fixes_dir.join("1240440.json"),
        r#"{"app_id":"1240440","fixes":[{"id":"capture_proton_log","label":"Detailed Proton log (temporary)","env":{"PROTON_LOG":"1"},"args":[],"applied_at":"2026-11-25T21:09:05-08:00","temporary":true}]}"#,
    )
    .unwrap();
    let game = f.home().join("probe-game");
    fs::write(
        &game,
        "#!/bin/sh\necho \"log:${PROTON_LOG:-none}\" > \"$OUT\"\n",
    )
    .unwrap();
    fs::set_permissions(&game, fs::Permissions::from_mode(0o755)).unwrap();
    let out_file = f.home().join("probe.out");
    let o = cmd(&f, &["run", "--", game.to_str().unwrap()])
        .env("CACHYPLAY_DEV", "1")
        .env("SteamAppId", "1240440")
        .env("OUT", &out_file)
        .output_fresh()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(
        fs::read_to_string(&out_file).unwrap().trim(),
        "log:1",
        "used for this start"
    );
    let left = fs::read_to_string(fixes_dir.join("1240440.json")).unwrap_or_default();
    assert!(
        !left.contains("capture_proton_log"),
        "and taken off: {left}"
    );
}

/// CachyPlay as Steam's compatibility tool: Steam runs `compat-run waitforexitandrun <game>`;
/// CachyPlay starts the chosen Proton through the runtime its manifest asks for, through the
/// launch helper, and records which Proton it was (Steam's log only shows CachyPlay's script).
#[test]
fn compat_run_starts_the_chosen_proton_through_its_runtime() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let root = f.steam_root();
    let out = f.home().join("ran.txt");
    // A fake runtime that runs what comes after "--", and a fake Proton that writes its arguments.
    let rt = root.join("steamapps/common/SteamLinuxRuntime_sniper");
    fs::create_dir_all(&rt).unwrap();
    fs::write(
        root.join("steamapps/appmanifest_1628350.acf"),
        "\"AppState\"\n{\n \"appid\" \"1628350\"\n \"name\" \"Steam Linux Runtime 3.0 (sniper)\"\n \"installdir\" \"SteamLinuxRuntime_sniper\"\n}\n",
    )
    .unwrap();
    let script = |p: &Path, body: &str| {
        fs::write(p, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    };
    script(
        &rt.join("_v2-entry-point"),
        &format!(
            "echo \"runtime $1\" >> '{}'; shift; shift; exec \"$@\"",
            out.display()
        ),
    );
    let ge = root.join("compatibilitytools.d/GE-Proton11-12");
    fs::create_dir_all(&ge).unwrap();
    fs::write(
        ge.join("compatibilitytool.vdf"),
        "\"compatibilitytools\"\n{\n \"compat_tools\"\n {\n  \"GE-Proton11-12\"\n  {\n   \"display_name\" \"GE-Proton11-12\"\n  }\n }\n}\n",
    )
    .unwrap();
    fs::write(
        ge.join("toolmanifest.vdf"),
        "\"manifest\"\n{\n \"version\" \"2\"\n \"commandline\" \"/proton %verb%\"\n \"require_tool_appid\" \"1628350\"\n}\n",
    )
    .unwrap();
    script(
        &ge.join("proton"),
        &format!(
            "echo \"proton $* tool=$STEAM_COMPAT_TOOL_PATHS\" >> '{}'",
            out.display()
        ),
    );
    // Choose GE-Proton11-12 for the game. Without a choice CachyPlay prefers proton-cachyos, and
    // a PC with the proton-cachyos package has one in /usr/share/steam/compatibilitytools.d that
    // this fake Steam knows nothing about.
    let choice = f.home().join(".local/share/cachyplay/compat-tool-choice");
    fs::create_dir_all(&choice).unwrap();
    fs::write(
        choice.join("1240440.json"),
        r#"{"tool":"GE-Proton11-12","at":"2026-12-03T05:00:00-08:00"}"#,
    )
    .unwrap();
    let o = cmd(
        &f,
        &["compat-run", "waitforexitandrun", "Game.exe", "-dx11"],
    )
    .env("SteamAppId", "1240440")
    .output()
    .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let ran = fs::read_to_string(&out).unwrap();
    assert!(ran.contains("runtime --verb=waitforexitandrun"), "{ran}");
    assert!(
        ran.contains("proton waitforexitandrun Game.exe -dx11"),
        "{ran}"
    );
    assert!(
        ran.contains("GE-Proton11-12") && ran.contains("SteamLinuxRuntime_sniper"),
        "{ran}"
    );
    // The launch helper ran and wrote down the Proton.
    let launches = f.home().join(".local/state/cachyplay/launches");
    let rec = fs::read_dir(&launches)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("1240440-"))
        .map(|e| fs::read_to_string(e.path()).unwrap())
        .expect("launch record");
    assert!(rec.contains("\"tool\": \"GE-Proton11-12\""), "{rec}");
}

/// Heroic and Lutris put `cachyplay run --app <id> --` in front of the game: the start is recorded
/// under that game, with the Proton from the command.
#[test]
fn heroic_and_lutris_starts_are_recorded_under_their_game() {
    let _t = shared_turn();
    let f = FakeSteam::new();
    let proton = f.home().join("tools/GE-Proton11-16");
    fs::create_dir_all(&proton).unwrap();
    let script = proton.join("proton");
    fs::write(&script, "#!/bin/sh\nexit 0\n").unwrap();
    fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let o = cmd(
        &f,
        &[
            "run",
            "--app",
            "heroic-Sugar",
            "--",
            script.to_str().unwrap(),
            "waitforexitandrun",
            "Hades.exe",
        ],
    )
    .output()
    .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let dir = f.home().join(".local/state/cachyplay/launches");
    let recs: Vec<_> = fs::read_dir(&dir).unwrap().flatten().collect();
    assert_eq!(recs.len(), 1);
    let name = recs[0].file_name().to_string_lossy().into_owned();
    assert!(name.starts_with("heroic-Sugar-"), "{name}");
    let text = fs::read_to_string(recs[0].path()).unwrap();
    assert!(text.contains("\"tool\": \"GE-Proton11-16\""), "{text}");
}

/// Gamescope from the game's display settings: the game starts inside it, with its options, and
/// the upscaler switches go into the game's environment.
#[test]
fn display_settings_start_the_game_inside_gamescope() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    ok(cmd(&f, &["apply", "1240440"])
        .env("CACHYPLAY_DEV", "1")
        .output()
        .unwrap());
    let lo = launch_options(&f);
    let game = fake_game(f.home());
    let tools = f.home().join("tools");
    fs::create_dir_all(&tools).unwrap();
    std::os::unix::fs::symlink("/bin/sh", tools.join("sh")).unwrap();
    let bin = f.home().join("bin");
    fs::create_dir_all(&bin).unwrap();
    let gs = bin.join("gamescope");
    // A stand-in that writes down its options (up to "--") and runs the game.
    fs::write(
        &gs,
        "#!/bin/sh\nopts=\"\"\nwhile [ \"$1\" != \"--\" ]; do opts=\"$opts $1\"; shift; done\nshift\necho \"$opts\" > \"$OUT.gamescope\"\nexec \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&gs, fs::Permissions::from_mode(0o755)).unwrap();
    let path = format!("{}:{}", bin.display(), tools.display());
    let display = f.home().join(".config/cachyplay/display");
    fs::create_dir_all(&display).unwrap();
    fs::write(
        display.join("1240440.json"),
        r#"{"gamescope":true,"screen_width":2560,"screen_height":1440,"render_percent":50,"upscale":"nis","fps_limit":60,"dlss_upgrade":true}"#,
    )
    .unwrap();
    let (code, out) = steam_launch(&f, &lo, &game, &[("PATH", &path)]);
    assert_eq!(code, 0);
    assert!(
        out.contains("args:-nosplash"),
        "the game still got its options: {out}"
    );
    assert!(out.contains("nvapi:1"), "Newest DLSS turns NVAPI on: {out}");
    let opts = fs::read_to_string(f.home().join("game-output.gamescope"))
        .expect("started inside gamescope");
    assert_eq!(opts.trim(), "-W 2560 -H 1440 -w 1280 -h 720 -F nis -r 60");
}

/// A pretend /etc/os-release for Arch Linux: Arch-based, but not CachyOS.
fn arch_os_release(f: &FakeSteam) -> std::path::PathBuf {
    let p = f.home().join("os-release-arch");
    fs::write(
        &p,
        "NAME=\"Arch Linux\"\nPRETTY_NAME=\"Arch Linux\"\nID=arch\n",
    )
    .unwrap();
    p
}

#[test]
fn on_another_system_commands_say_its_made_for_cachyos() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let arch = arch_os_release(&f);
    let original = fs::read_to_string(f.localconfig()).unwrap();
    for args in [&["list"][..], &["apply", "1240440"], &["doctor"]] {
        let o = cmd(&f, args)
            .env(cachyplay_core::os::TEST_OS_RELEASE, &arch)
            .output()
            .unwrap();
        assert_eq!(o.status.code(), Some(2), "{args:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(
            err.contains("CachyPlay is made for CachyOS, and this is Arch Linux."),
            "{args:?}: {err}"
        );
    }
    // Nothing changed, and nothing of CachyPlay's was written.
    assert_eq!(fs::read_to_string(f.localconfig()).unwrap(), original);
    assert!(!f.home().join(".local/state/cachyplay").exists());
    // The version, help and the quick self-test (GitHub's release build runs it) still answer.
    for args in [&["--version"][..], &["--help"], &["--self-test", "--quick"]] {
        ok(cmd(&f, args)
            .env(cachyplay_core::os::TEST_OS_RELEASE, &arch)
            .output()
            .unwrap());
    }
}

#[test]
fn on_another_system_a_game_still_starts_untouched() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    // Set up on CachyOS, with a fix that adds an environment variable…
    ok(cmd(&f, &["apply", "1240440"])
        .env("CACHYPLAY_DEV", "1")
        .output()
        .unwrap());
    let lo = launch_options(&f);
    assert!(lo.contains(" run "), "{lo}");
    let game = fake_game(f.home());
    let state = f.home().join(".local/state/cachyplay");
    let _ = fs::remove_dir_all(&state);
    // …then started on Arch: the game runs as Steam asked, with its arguments, and CachyPlay
    // writes no record.
    let arch = arch_os_release(&f);
    let arch = arch.to_str().unwrap();
    let (code, out) = steam_launch(
        &f,
        &lo,
        &game,
        &[(cachyplay_core::os::TEST_OS_RELEASE, arch)],
    );
    assert_eq!(code, 0);
    assert!(out.contains("-nosplash"), "{out}");
    assert!(!state.join("launches").exists(), "a record was written");
}

/// A report names Plasma's and KWin's versions from their packages and never starts them: without a
/// screen plasmashell crashes and leaves a core dump (27 per run of StowLock's checks).
#[test]
fn a_report_never_starts_plasmashell_or_kwin() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let bin = f.home().join("desktop-bin");
    fs::create_dir_all(&bin).unwrap();
    let started = f.home().join("started");
    let program = |name: &str, script: &str| {
        let file = bin.join(name);
        fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    };
    for p in ["plasmashell", "kwin_wayland"] {
        program(
            p,
            &format!("echo {p} >> '{}'; echo {p} 9.9.9", started.display()),
        );
    }
    program(
        "pacman",
        "case \"$2\" in plasma-workspace) echo \"$2 6.5.4-1\" ;; kwin) echo \"$2 6.5.3-2\" ;; esac",
    );
    ok(cmd(&f, &["report", "1240440"])
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .unwrap());
    let ran = fs::read_to_string(&started).unwrap_or_default();
    assert!(ran.is_empty(), "the report started: {ran}");
    let zip_path = fs::read_dir(f.home().join("Desktop"))
        .unwrap()
        .flatten()
        .next()
        .unwrap()
        .path();
    let mut z = zip::ZipArchive::new(fs::File::open(&zip_path).unwrap()).unwrap();
    let mut all = String::new();
    for i in 0..z.len() {
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut z.by_index(i).unwrap(), &mut bytes).unwrap();
        all.push_str(&String::from_utf8_lossy(&bytes));
    }
    assert!(all.contains("- Plasma 6.5.4\n") && all.contains("- KWin 6.5.3\n"));
}

/// The screens are only asked for when there is one: kscreen-doctor needs it, like plasmashell.
#[test]
fn a_report_without_a_screen_asks_no_screen_tools() {
    let _turn = shared_turn();
    let f = FakeSteam::new();
    let bin = f.home().join("desktop-bin");
    fs::create_dir_all(&bin).unwrap();
    let started = f.home().join("started");
    for p in ["kscreen-doctor", "xrandr"] {
        let file = bin.join(p);
        fs::write(
            &file,
            format!("#!/bin/sh\necho {p} >> '{}'\n", started.display()),
        )
        .unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let asked = |session: &str, env: &[(&str, &str)]| {
        let _ = fs::remove_file(&started);
        ok(cmd(&f, &["report", "1240440"])
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("XDG_SESSION_TYPE", session)
            .envs(env.iter().copied())
            .output()
            .unwrap());
        fs::read_to_string(&started).unwrap_or_default()
    };
    assert_eq!(asked("wayland", &[]), "");
    assert_eq!(asked("x11", &[("DISPLAY", "")]), "");
    // With a screen, as before.
    assert!(asked("wayland", &[("WAYLAND_DISPLAY", "wayland-0")]).starts_with("kscreen-doctor\n"));
    assert!(asked("x11", &[("DISPLAY", ":0")]).starts_with("xrandr\n"));
}

/// The page of a release on GitHub shows that version's own section of the changelog (betas used
/// to get none).
#[test]
fn a_release_shows_its_own_changelog_section() {
    let _turn = shared_turn();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/release-notes.sh");
    let notes = |v: &str| Command::new("sh").arg(&script).arg(v).output().unwrap();
    let this = ok(notes(concat!("v", env!("CARGO_PKG_VERSION"))));
    assert!(this.contains("- **"), "{this}");
    assert!(!this.contains("\n## ["), "{this}");
    assert_ne!(this, ok(notes("0.1.0-beta.62")));
    assert!(
        !notes("0.1.0-beta.6").status.success()
            || ok(notes("0.1.0-beta.6")) != ok(notes("0.1.0-beta.62"))
    );
    assert!(!notes("99.0.0").status.success());
}
