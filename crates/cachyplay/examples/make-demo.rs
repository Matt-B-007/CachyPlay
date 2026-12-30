// SPDX-License-Identifier: GPL-3.0-or-later
//! Build a demo home folder for screenshots, the window check and trying the window, from scratch.
//!
//! Every date is worked out from now, so "Today" and "Yesterday" are always right and the demo
//! never drifts. Run it again to reset.
//!
//! ```text
//! cargo run -p cachyplay --example make-demo -- /tmp/demohome [path/to/cachyplay]
//! ```
//!
//! Then start the window with the command it prints. The games, matching the design mockups:
//!
//! - Halo Infinite: crashed once, fixed (Graphics add-ons off), then stutter from heat; the
//!   frame-rate cap fixed it. Five recordings, recording every start.
//! - Moon Sweepers: crashes after 9 s in Direct3D 11; testing Direct3D 12, 1 of 3 clean runs,
//!   playing now (7 min in). A Unity game.
//! - Cyberpunk 2077: two crashes, a fix this morning, then a start that ended after 12 s: the
//!   window asks "What happened?".
//! - Deep Rock Galactic: six starts, no problems, never recorded.
//! - Elden Ring: runs fine with your own launch options.
//! - The Witcher 3: not set up; played for 70 hours last spring, before Steam's log (Working).
//! - Stardew Valley: not set up; opened once for 4 minutes (Started, not sure yet). Turning
//!   CachyPlay on for it waits for Steam to close (Steam is open), with "Apply now".
//! - DOOM Eternal, Hades: not set up, never played (Other games).
//! - Hades (Heroic, Epic) and Celeste (Lutris, Linux version): from the other launchers.

use cachyplay_core::clock::{self, DateTime};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

const ACCOUNT: &str = "22202";
const H: &str = "1240440";
const M: &str = "5335510";
const C: &str = "1091500";
/// Freezes with the sound still going; not set up in CachyPlay.
const F: &str = "7770010";
const PROTON_10: &str = "'~/.local/share/Steam/steamapps/common/Proton 10.0'/proton";
const PROTON: &str = "'~/.local/share/Steam/steamapps/common/Proton - Experimental'/proton";
const GE: &str = "'~/.local/share/Steam/compatibilitytools.d/GE-Proton11-12-x86_64'/proton";

const GAMES: [(&str, &str, (u8, u8, u8)); 10] = [
    ("1240440", "Halo Infinite", (18, 50, 74)),
    ("5335510", "Moon Sweepers", (42, 30, 58)),
    ("1091500", "Cyberpunk 2077", (58, 30, 38)),
    ("548430", "Deep Rock Galactic", (59, 42, 20)),
    ("1245620", "Elden Ring", (52, 46, 28)),
    ("782330", "DOOM Eternal", (60, 24, 20)),
    ("1145360", "Hades", (50, 18, 22)),
    ("292030", "The Witcher 3", (30, 40, 34)),
    ("413150", "Stardew Valley", (34, 52, 30)),
    (F, "Harbor Lights", (24, 44, 62)),
];

/// One start: game, when, how long (None while running), Proton, extra arguments.
struct Start {
    app: &'static str,
    at: DateTime,
    secs: Option<i64>,
    tool: &'static str,
    args: &'static str,
}

#[derive(Default)]
struct Demo {
    now: DateTime,
    starts: Vec<Start>,
    crashes: Vec<DateTime>,
    /// Starts through CachyPlay: game, when, how long, what it applied.
    launches: Vec<(&'static str, DateTime, Option<i64>, Vec<&'static str>)>,
    notes: BTreeMap<&'static str, BTreeMap<String, Value>>,
    recordings: Vec<(&'static str, DateTime, i64, &'static str)>,
}

/// What a start can carry besides its game, time and length.
#[derive(Default)]
struct Extra {
    tool: Option<&'static str>,
    args: &'static str,
    through: Option<Vec<&'static str>>,
    crash_after: Option<i64>,
    note: Option<&'static str>,
    record: Option<&'static str>,
}

impl Demo {
    /// A time `days` ago; with `clock` ("21:40") at that time of that day, else now minus h/m.
    fn at(&self, days: i64, hours: i64, minutes: i64, clock_at: Option<&str>) -> DateTime {
        let mut t = self.now - clock::days(days);
        if let Some(c) = clock_at {
            let (hh, mm) = c.split_once(':').unwrap();
            t = clock::at(
                t.year().into(),
                t.month() as u32,
                t.day() as u32,
                hh.parse().unwrap(),
                mm.parse().unwrap(),
                0,
            );
        }
        t - clock::hours(hours) - clock::mins(minutes)
    }
    fn day(&self, days: i64, clock_at: &str) -> DateTime {
        self.at(days, 0, 0, Some(clock_at))
    }
    fn ago(&self, days: i64, hours: i64, minutes: i64) -> DateTime {
        self.at(days, hours, minutes, None)
    }
    fn start(&mut self, app: &'static str, at: DateTime, secs: Option<i64>, x: Extra) {
        self.starts.push(Start {
            app,
            at,
            secs,
            tool: x.tool.unwrap_or(PROTON),
            args: x.args,
        });
        // As the Python generator did: a start "through CachyPlay" with nothing applied isn't
        // recorded as one (Deep Rock Galactic's starts read as plain Steam starts).
        if let Some(applied) = x.through.filter(|a| !a.is_empty()) {
            self.launches.push((app, at, secs, applied));
        }
        if let Some(after) = x.crash_after {
            self.crashes.push(at + clock::secs(after));
        }
        if let Some(kind) = x.note {
            self.notes.entry(app).or_default().insert(
                at.strftime("%Y-%m-%dT%H:%M:%S").to_string(),
                json!({ "kind": kind }),
            );
        }
        if let (Some(kind), Some(s)) = (x.record, secs) {
            self.recordings.push((app, at, s, kind));
        }
    }
}

fn ge(through: &[&'static str]) -> Extra {
    Extra {
        tool: Some(GE),
        through: Some(through.to_vec()),
        ..Default::default()
    }
}

/// Every start in the demo.
fn starts(d: &mut Demo) {
    // Halo Infinite: a crash, a fix, clean runs, then heat stutter and the cap.
    let add = ["Fix: Graphics add-ons off"];
    let cap = ["Fix: Graphics add-ons off", "Fix: Capped at 116 FPS"];
    let t = d.day(9, "19:10");
    d.start(
        H,
        t,
        Some(2 * 3600 + 300),
        Extra {
            tool: Some(GE),
            ..Default::default()
        },
    );
    let t = d.day(8, "18:36");
    d.start(
        H,
        t,
        Some(240),
        Extra {
            tool: Some(GE),
            crash_after: Some(236),
            ..Default::default()
        },
    );
    for (day, clock_at, secs, record) in [
        (8, "20:05", 3700, None),
        (7, "20:30", 2900, None),
        (6, "21:00", 3300, None),
        (5, "20:00", 3600, Some("heat")),
    ] {
        let t = d.day(day, clock_at);
        d.start(H, t, Some(secs), Extra { record, ..ge(&add) });
    }
    let t = d.day(2, "22:05");
    d.start(
        H,
        t,
        Some(48 * 60),
        Extra {
            note: Some("network"),
            record: Some("smooth"),
            ..ge(&add)
        },
    );
    let t = d.day(1, "20:12");
    d.start(
        H,
        t,
        Some(64 * 60),
        Extra {
            record: Some("heat"),
            ..ge(&add)
        },
    );
    let t = d.ago(0, 10, 0);
    d.start(H, t, Some(38 * 60), ge(&cap));
    let t = d.ago(0, 7, 0);
    d.start(
        H,
        t,
        Some(52 * 60),
        Extra {
            record: Some("shaders-fading"),
            ..ge(&cap)
        },
    );
    let t = d.ago(0, 4, 0);
    d.start(
        H,
        t,
        Some(45 * 60),
        Extra {
            record: Some("smooth"),
            ..ge(&cap)
        },
    );

    // Moon Sweepers: works for a while, the game updates, then crashes after 9 s in Direct3D 11.
    for (day, clock_at, secs) in [
        (6, "18:00", 3 * 3600),
        (4, "19:30", 2 * 3600),
        (3, "20:15", 5400),
    ] {
        let t = d.day(day, clock_at);
        d.start(M, t, Some(secs), Extra::default());
    }
    for (k, clock_at) in ["19:02", "19:20", "20:40", "21:05", "21:22", "21:31"]
        .iter()
        .enumerate()
    {
        let k = k as i64;
        let t = d.day(1, clock_at);
        d.start(
            M,
            t,
            Some(9 + k % 2),
            Extra {
                crash_after: Some(8 + k % 2),
                ..Default::default()
            },
        );
    }
    let d3d12 = ["Fix: Start in Direct3D 12"];
    let t = d.ago(0, 8, 0);
    d.start(M, t, Some(42 * 60), ge(&d3d12));
    let t = d.ago(0, 0, 7);
    d.start(M, t, None, ge(&d3d12));

    // Cyberpunk 2077: two crashes, a fix this morning, then 12 s.
    let t = d.day(4, "20:00");
    d.start(C, t, Some(2 * 3600), Extra::default());
    let t = d.day(2, "20:30");
    d.start(
        C,
        t,
        Some(600),
        Extra {
            crash_after: Some(580),
            ..Default::default()
        },
    );
    let t = d.day(2, "21:10");
    d.start(
        C,
        t,
        Some(420),
        Extra {
            crash_after: Some(410),
            ..Default::default()
        },
    );
    let t = d.ago(0, 2, 0);
    d.start(
        C,
        t,
        Some(12),
        Extra {
            through: Some(vec!["Fix: New NVIDIA graphics feature off"]),
            ..Default::default()
        },
    );

    // Deep Rock Galactic and Elden Ring: fine.
    for (day, mins) in [(13, 80), (11, 125), (9, 100), (6, 95), (3, 75), (1, 80)] {
        let t = d.day(day, "20:30");
        d.start(
            "548430",
            t,
            Some(mins * 60),
            Extra {
                through: Some(vec![]),
                ..Default::default()
            },
        );
    }
    for (day, mins) in [(10, 140), (5, 95), (2, 120)] {
        let t = d.day(day, "21:00");
        d.start("1245620", t, Some(mins * 60), Extra::default());
    }

    // Harbor Lights: froze, crashed, froze, and then nobody said how the last start ended.
    for (day, tool, secs, crash_after, note) in [
        (4, GE, 1500, None, Some("froze")),
        (3, GE, 420, Some(415), None),
        (2, GE, 900, None, Some("froze")),
    ] {
        let t = d.day(day, "19:45");
        let x = Extra {
            tool: Some(tool),
            crash_after,
            note,
            ..Default::default()
        };
        d.start(F, t, Some(secs), x);
    }
    let t = d.ago(0, 5, 0);
    let x = Extra {
        tool: Some(PROTON_10),
        ..Default::default()
    };
    d.start(F, t, Some(50 * 60), x);
}

/// A small seeded random number generator (the recordings only need to look the same each run).
struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }
    /// 0.0 ≤ x < 1.0
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn int(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() * (hi - lo + 1) as f64) as i64
    }
}

/// A MangoHud recording: "heat" (a hot GPU slows frames for a stretch), "shaders-fading" (early
/// shader stutter that dies away) or "smooth".
fn recording(kind: &str, secs: i64, seed: u64) -> String {
    let mut rnd = Rng::new(seed);
    let mut rows = vec![
        "os,cpu,gpu,ram,kernel,driver,cpuscheduler".to_string(),
        "Linux,AMD Ryzen 7 9800X3D,NVIDIA GeForce RTX 5080,32GB,6.18,580.95,".to_string(),
        "fps,frametime,cpu_load,gpu_load,cpu_temp,gpu_temp,gpu_core_clock,gpu_mem_clock,gpu_vram_used,gpu_power,ram_used,swap_used,process_rss,elapsed".to_string(),
    ];
    let secs_f = secs as f64;
    let (mut t, mut i) = (0.0f64, 0i64);
    let heat_from = secs_f * 0.64;
    let rate = match kind {
        "heat" => 900,
        "shaders-fading" => 9000,
        _ => 0,
    };
    let marks = [0.2, 0.52, 0.88].map(|f| (secs_f * 118.0 * f) as i64);
    while t < secs_f {
        let mut ms = 8.5 + (rnd.next() - 0.5) * 1.4;
        let hot = kind == "heat" && heat_from <= t && t < heat_from + 200.0;
        let mut clock_mhz = 2610 + rnd.int(-15, 15);
        let mut temp = 70.0 + 4.0 * (t / 600.0).sin();
        if hot {
            temp = 83.0;
            ms *= 1.35; // a hot GPU slows every frame down a little, not just the spikes
            if i % 2400 < 240 {
                clock_mhz = 1850 + rnd.int(-40, 40);
            }
            if i % 2400 == 120 {
                ms = 30.0 + rnd.next() * 12.0 + if i % 7200 == 120 { 70.0 } else { 0.0 };
            }
        }
        let early =
            t < 175.0 || (kind != "smooth" && secs_f * 0.34 < t && t < secs_f * 0.34 + 60.0);
        if early && rate > 0 && i % rate == 0 && i > 0 {
            ms = 24.0
                + rnd.next() * 30.0
                + if kind == "heat" && rnd.next() < 0.12 {
                    90.0
                } else {
                    0.0
                };
        }
        if kind == "heat" && marks.contains(&i) {
            ms = 26.0;
        }
        if kind != "smooth" && (t - secs_f * 0.34).abs() < 0.01 {
            ms = 2600.0; // loading a new area
        }
        rows.push(format!(
            "{:.0},{ms:.3},35,92,62,{temp:.0},{clock_mhz},10501,7.8,280,14.2,0.4,6.1,{}",
            1000.0 / ms,
            (t * 1e9) as i64
        ));
        t += ms / 1000.0;
        i += 1;
    }
    rows.join("\n") + "\n"
}

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap_or_else(|e| panic!("writing {}: {e}", path.display()));
}

fn jwrite(path: &Path, v: &Value) {
    write(path, &serde_json::to_string_pretty(v).unwrap());
}

/// RFC 3339 with the local offset ("2026-12-12T19:10:00-08:00").
fn iso(t: DateTime) -> String {
    clock::rfc3339_secs(&clock::local(t).unwrap())
}

fn unix(t: DateTime) -> i64 {
    clock::local(t).unwrap().timestamp().as_second()
}

/// A plain cover: the game's colour, darker towards the bottom, with diagonal stripes.
fn cover(path: &Path, (r, g, b): (u8, u8, u8)) {
    let (w, h) = (600u32, 900u32);
    let mut px = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        let f = 0.55 + 0.45 * (1.0 - y as f64 / h as f64);
        for x in 0..w {
            let k = if (x + y) % 240 < 120 { 1.6 } else { 1.3 };
            for c in [r, g, b] {
                px.push((c as f64 * f * k).min(255.0) as u8);
            }
        }
    }
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&px).unwrap();
}

fn main() {
    let mut args = std::env::args().skip(1);
    let home = PathBuf::from(args.next().unwrap_or_else(|| "/tmp/demohome".into()));
    // The command-line app next to this example's build (target/<profile>/cachyplay).
    let built = args.next().map(PathBuf::from).unwrap_or_else(|| {
        let exe = std::env::current_exe().unwrap();
        exe.parent()
            .and_then(Path::parent)
            .unwrap()
            .join("cachyplay")
    });
    if home.exists() {
        fs::remove_dir_all(&home).unwrap();
    }
    fs::create_dir_all(&home).unwrap();
    let home = home.canonicalize().unwrap();
    // Installed where CachyPlay installs itself, so the demo doesn't ask to be installed.
    let cli = home.join(".local/bin/cachyplay");
    let steam = home.join(".local/share/Steam");
    let data = home.join(".local/share/cachyplay");
    let state = home.join(".local/state/cachyplay");
    let config = home.join(".config/cachyplay");
    let wrap = format!(
        "sh -c '[ -x \"$0\" ] && exec \"$0\" run -- \"$@\"; exec \"$@\"' {} %command%",
        cli.display()
    );

    // Now, to the second.
    let n = clock::now_local();
    let now = clock::at(
        n.year().into(),
        n.month() as u32,
        n.day() as u32,
        n.hour() as u32,
        n.minute() as u32,
        n.second() as u32,
    );
    let mut d = Demo {
        now,
        ..Default::default()
    };
    starts(&mut d);

    fs::create_dir_all(cli.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&built, &cli).unwrap();

    // Steam: account, library, games, covers.
    write(
        &steam.join("config/loginusers.vdf"),
        "\"users\"\n{\n\t\"76561197960287930\"\n\t{\n\t\t\"PersonaName\"\t\t\"Matt\"\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}\n",
    );
    write(
        &steam.join("steamapps/libraryfolders.vdf"),
        &format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            steam.display()
        ),
    );
    let updated_moon = unix(d.day(1, "18:50"));
    let updated_other = unix(d.ago(20, 0, 0));
    for (app, name, rgb) in GAMES {
        let updated = if app == M {
            updated_moon
        } else {
            updated_other
        };
        write(
            &steam.join(format!("steamapps/appmanifest_{app}.acf")),
            &format!("\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"name\"\t\t\"{name}\"\n\t\"installdir\"\t\t\"{name}\"\n\t\"buildid\"\t\t\"1\"\n\t\"LastUpdated\"\t\t\"{updated}\"\n}}\n"),
        );
        fs::create_dir_all(steam.join("steamapps/common").join(name)).unwrap();
        // Newer Steam keeps covers in librarycache/<appid>/; any image type is read.
        cover(
            &steam.join(format!("appcache/librarycache/{app}/library_600x900.png")),
            rgb,
        );
    }
    write(
        &steam.join("steamapps/common/Moon Sweepers/Moon Sweepers_Data/globalgamemanagers"),
        "",
    );
    // The files each engine leaves, so the game pages show an engine tag. Elden Ring stays
    // unrecognised, to show a page without one.
    write(
        &steam.join("steamapps/common/Halo Infinite/HaloInfinite.exe"),
        "",
    );
    fs::create_dir_all(steam.join("steamapps/common/Halo Infinite/deploy")).unwrap();
    write(
        &steam
            .join("steamapps/common/Deep Rock Galactic/FSD/Binaries/Win64/FSD-Win64-Shipping.exe"),
        "",
    );
    fs::create_dir_all(steam.join("steamapps/common/Cyberpunk 2077/archive/pc/content")).unwrap();
    for (folder, version) in [
        ("Proton 10.0", "1756993463 proton-10.0-4\n"),
        (
            "Proton - Experimental",
            "1761000000 experimental-11.0-20261120\n",
        ),
    ] {
        let dir = steam.join("steamapps/common").join(folder);
        write(&dir.join("proton"), "");
        write(&dir.join("version"), version);
    }
    write(
        &steam.join("compatibilitytools.d/GE-Proton11-12-x86_64/compatibilitytool.vdf"),
        "\"compatibilitytools\"\n{\n \"compat_tools\"\n {\n  \"GE-Proton11-12\"\n  {\n   \"install_path\" \".\"\n   \"display_name\" \"GE-Proton11-12\"\n   \"from_oslist\" \"windows\"\n   \"to_oslist\" \"linux\"\n  }\n }\n}\n",
    );
    write(
        &home.join(".local/share/vulkan/implicit_layer.d/mangohud.json"),
        "{\"file_format_version\":\"1.0.0\",\"layer\":{\"name\":\"VK_LAYER_MANGOHUD_overlay_x86_64\",\"type\":\"GLOBAL\",\"library_path\":\"/usr/lib/mangohud/libMangoHud.so\",\"api_version\":\"1.3.0\",\"implementation_version\":\"1\",\"description\":\"Vulkan Hud Overlay\",\"enable_environment\":{\"MANGOHUD\":\"1\"},\"disable_environment\":{\"DISABLE_MANGOHUD\":\"1\"}}}\n",
    );
    let opts: BTreeMap<&str, String> = [H, M, C, "548430"]
        .iter()
        .map(|a| (*a, wrap.clone()))
        .chain([("1245620", "PROTON_LOG=1 %command%".to_string())])
        .collect();
    // Steam's own record of play, which reaches back further than its log.
    let played: BTreeMap<&str, (i64, i64)> = [
        ("292030", (unix(d.ago(240, 0, 0)), 4200)),
        ("413150", (unix(d.ago(12, 0, 0)), 4)),
    ]
    .into_iter()
    .collect();
    let mut apps = String::new();
    for (a, _, _) in GAMES {
        apps.push_str(&format!(
            "\t\t\t\t\t\"{a}\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"{}\"\n",
            played.get(a).map_or(1, |p| p.0)
        ));
        if let Some(p) = played.get(a) {
            apps.push_str(&format!("\t\t\t\t\t\t\"Playtime\"\t\t\"{}\"\n", p.1));
        }
        if let Some(o) = opts.get(a) {
            apps.push_str(&format!(
                "\t\t\t\t\t\t\"LaunchOptions\"\t\t\"{}\"\n",
                o.replace('"', "\\\"")
            ));
        }
        apps.push_str("\t\t\t\t\t}\n");
    }
    write(
        &steam.join(format!("userdata/{ACCOUNT}/config/localconfig.vdf")),
        &format!("\"UserLocalConfigStore\"\n{{\n\t\"Software\"\n\t{{\n\t\t\"Valve\"\n\t\t{{\n\t\t\t\"Steam\"\n\t\t\t{{\n\t\t\t\t\"apps\"\n\t\t\t\t{{\n{apps}\t\t\t\t}}\n\t\t\t}}\n\t\t}}\n\t}}\n}}\n"),
    );

    // A Heroic game (Epic, through Legendary) with its own settings, and a Lutris game.
    let heroic = home.join(".config/heroic");
    jwrite(
        &heroic.join("legendaryConfig/legendary/installed.json"),
        &json!({ "Sugar": { "app_name": "Sugar", "title": "Hades", "install_path": home.join("Games/Heroic/Hades"), "platform": "Windows" } }),
    );
    jwrite(
        &heroic.join("GamesConfig/Sugar.json"),
        &json!({ "Sugar": { "wrapperOptions": [], "winePrefix": home.join("Games/Heroic/Prefixes/Hades"), "wineVersion": { "bin": steam.join("compatibilitytools.d/GE-Proton11-12-x86_64/proton"), "name": "Proton - GE-Proton11-12", "type": "proton" } }, "version": "v0", "explicit": true }),
    );
    write(&home.join("Games/Heroic/Hades/x64/Hades.exe"), "");
    write(
        &home.join(".local/share/lutris/games/celeste-1712345678.yml"),
        &format!(
            "game:\n  exe: {0}/Games/celeste/Celeste\n  working_dir: {0}/Games/celeste\n",
            home.display()
        ),
    );
    write(&home.join("Games/celeste/Celeste"), "");

    // Steam's console log: every start and stop, oldest first.
    let mut events: Vec<(DateTime, String)> = Vec::new();
    for s in &d.starts {
        let cmd = format!(
            "~/.local/share/Steam/steamrt64/steam-launch-wrapper -- reaper SteamLaunch AppId={} -- {} waitforexitandrun 'game.exe'{}",
            s.app,
            s.tool,
            if s.args.is_empty() { String::new() } else { format!(" {}", s.args) }
        );
        events.push((
            s.at,
            format!(
                "Game process added : AppID {} \"{cmd}\", ProcID 1, IP 0.0.0.0:0",
                s.app
            ),
        ));
        if let Some(secs) = s.secs {
            events.push((
                s.at + clock::secs(secs),
                format!("Game process removed: AppID {} \"{cmd}\", ProcID 1", s.app),
            ));
        }
    }
    events.sort();
    let console: String = events
        .iter()
        .map(|(t, l)| format!("[{}] {l}\n", t.strftime("%Y-%m-%d %H:%M:%S")))
        .collect();
    write(&steam.join("logs/console_log.txt"), &console);

    // The kernel log: one NVIDIA hang (Xid 109) per crash.
    let mut crashes = d.crashes.clone();
    crashes.sort();
    let kernel: String = crashes
        .iter()
        .map(|t| format!("{} demo kernel: NVRM: Xid (PCI:0000:02:00): 109, pid=4874, name=GameThread, channel 0xa, errorString CTX SWITCH TIMEOUT\n", iso(*t)))
        .collect();
    write(&home.join("kernel.log"), &kernel);
    write(&home.join("proc/1/comm"), "steam\n");

    // A graphics add-on that loads into every game, so the broken game has a one-click fix ("Graphics
    // add-ons off") on every PC, not only where such an add-on happens to be installed.
    jwrite(
        &home.join(".local/share/vulkan/implicit_layer.d/demo-overlay.json"),
        &json!({
            "file_format_version": "1.0.0",
            "layer": {
                "name": "VK_LAYER_DEMO_overlay",
                "type": "GLOBAL",
                "library_path": "/nonexistent/libdemo-overlay.so",
                "api_version": "1.3.0",
                "implementation_version": "1",
                "description": "Demo overlay",
                "disable_environment": { "DISABLE_DEMO_OVERLAY": "1" },
            },
        }),
    );

    // CachyPlay's own records.
    write(
        &config.join("settings.json"),
        "{\"settings_version\":2,\"tour_seen\":true,\"theme\":\"dark\",\"channel\":\"beta\"}",
    );
    for (app, t, secs, applied) in &d.launches {
        jwrite(
            &state.join(format!(
                "launches/{app}-{}.json",
                t.strftime("%Y-%m-%d_%H-%M-%S")
            )),
            &json!({
                "app_id": app, "started_at": iso(*t + clock::secs(1)),
                "runtime_secs": secs.map_or(0.0, |s| s as f64), "exit_code": secs.map(|_| 0), "signal": null,
                "failed": false, "passthrough": false, "applied": applied, "skipped": [], "prep_error": null,
                "running": secs.is_none(),
            }),
        );
    }
    let fix = |id: &str, label: &str, when: DateTime, env: Value, args: Value| json!({ "id": id, "label": label, "env": env, "args": args, "applied_at": iso(when), "temporary": false });
    let mut layers_off = fix(
        "disable_vulkan_layers",
        "Graphics add-ons off",
        d.day(8, "19:40"),
        json!({ "VK_LOADER_LAYERS_DISABLE": "~implicit~" }),
        json!([]),
    );
    layers_off["verdict"] = json!(true);
    jwrite(
        &data.join(format!("fixes/{H}.json")),
        &json!({ "app_id": H, "fixes": [
            layers_off,
            fix("frame_cap", "Capped at 116 FPS", d.day(1, "21:20"), json!({ "DXVK_FRAME_RATE": "116", "VKD3D_FRAME_RATE": "116" }), json!([])),
        ] }),
    );
    jwrite(
        &data.join(format!("fixes/{M}.json")),
        &json!({ "app_id": M, "fixes": [fix("unity_d3d12", "Start in Direct3D 12", d.day(1, "21:40"), json!({}), json!(["-force-d3d12"]))] }),
    );
    jwrite(
        &data.join(format!("fixes/{C}.json")),
        &json!({ "app_id": C, "fixes": [fix("nvidia_raw_access_chains", "New NVIDIA graphics feature off", d.ago(0, 2, 10), json!({ "VKD3D_DISABLE_EXTENSIONS": "VK_NV_raw_access_chains", "DXVK_CONFIG": "dxvk.enableNvRawAccessChains = False" }), json!([]))] }),
    );
    for (app, n) in &d.notes {
        jwrite(
            &data.join(format!("run-notes/{app}.json")),
            &if *app == F {
                // Several things changed since its last start, and settings written down.
                let at = |h| d.ago(0, h, 0).strftime("%Y-%m-%dT%H:%M:%S").to_string();
                json!({
                    "notes": n,
                    "my_changes": [
                        { "at": at(3), "text": "Updated the BIOS" },
                        { "at": at(2), "text": "Removed the high-res texture pack" }
                    ],
                    "in_game": [{ "at": at(72), "text": "async compute off, max frame rate 240" }]
                })
            } else {
                json!({ "notes": n })
            },
        );
    }
    // The graphics card during Harbor Lights' last start.
    let start = d.ago(0, 5, 0);
    let mut card = String::from("timestamp, temperature.gpu\n");
    for i in 0..20 {
        card.push_str(&format!(
            "{}.000, 70.{i}, 134.96 W, 1912 MHz, 7000 MHz, {} MiB, 12288 MiB\n",
            (start + clock::mins(i)).strftime("%Y/%m/%d %H:%M:%S"),
            7000 + i * 30
        ));
    }
    write(
        &state.join(format!(
            "gpu-logs/{F}-{}.csv",
            start.strftime("%Y-%m-%dT%H-%M-%S")
        )),
        &card,
    );
    jwrite(
        &state.join("performance/choices.json"),
        &json!({ "every_start": [H], "next_start": [] }),
    );
    jwrite(
        &data.join("waiting-for-steam.json"),
        &json!([{ "action": "enable", "app_id": "413150" }]),
    );
    for (k, (app, t, secs, kind)) in d.recordings.iter().enumerate() {
        let f = state.join(format!(
            "performance/{app}/HaloInfinite_{}.csv",
            t.strftime("%Y-%m-%d_%H-%M-%S")
        ));
        write(&f, &recording(kind, *secs, k as u64));
        let end =
            std::time::UNIX_EPOCH + std::time::Duration::from_secs((unix(*t) + secs - 5) as u64);
        fs::File::options()
            .write(true)
            .open(&f)
            .unwrap()
            .set_modified(end)
            .unwrap();
    }

    let env = format!(
        "HOME={0} XDG_CONFIG_HOME={0}/.config XDG_DATA_HOME={0}/.local/share XDG_STATE_HOME={0}/.local/state CACHYPLAY_KERNEL_LOG_FILE={0}/kernel.log CACHYPLAY_PROC_ROOT={0}/proc",
        home.display()
    );
    println!(
        "Demo ready in {}. Start the window with:\n  env {env} target/debug/cachyplay-gui",
        home.display()
    );
}
