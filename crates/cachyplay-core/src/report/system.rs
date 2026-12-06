// SPDX-License-Identifier: GPL-3.0-or-later
//! Facts about the PC for bug reports: drivers, Vulkan, packages, hardware hints, mounts.

use super::*;

pub(super) fn tail_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join("\n") + "\n"
}

pub use crate::evidence::drop_noise;

pub(super) fn system_info() -> serde_json::Value {
    let read = |p: &str| fs::read_to_string(p).ok().map(|s| s.trim().to_string());
    let os = read("/etc/os-release").and_then(|t| {
        t.lines().find_map(|l| {
            l.strip_prefix("PRETTY_NAME=")
                .map(|v| v.trim_matches('"').to_string())
        })
    });
    let cpuinfo = read("/proc/cpuinfo").unwrap_or_default();
    let cpu_model = cpuinfo.lines().find_map(|l| {
        l.strip_prefix("model name")
            .and_then(|r| r.split_once(':'))
            .map(|(_, v)| v.trim().to_string())
    });
    let pkgs = capture("pacman", &["-Q"], TOOL_TIMEOUT).map(|t| gaming_packages(&t));
    json!({
        "os": os,
        "kernel": read("/proc/sys/kernel/osrelease"),
        "cpu": cpu_model,
        "cpu_level": cpu_level(&cpuinfo),
        "gpus": gpu_vendors(Path::new("/sys/class/drm")),
        "nvidia_driver": read("/sys/module/nvidia/version"),
        "vulkan_devices": capture("vulkaninfo", &["--summary"], TOOL_TIMEOUT).map(|t| vulkan_devices(&t)),
        "vulkan_layers": capture("vulkaninfo", &["--summary"], TOOL_TIMEOUT).map(|t| vulkan_layers(&t)),
        "session_type": std::env::var("XDG_SESSION_TYPE").ok(),
        "desktop": std::env::var("XDG_CURRENT_DESKTOP").ok(),
        "ntsync": Path::new("/dev/ntsync").exists(),
        "game_performance": crate::sys::which("game-performance").map(|p| p.display().to_string()),
        "packages": pkgs,
        "recent_driver_updates": recent_driver_updates(),
    })
}

/// The "Devices:" part of `vulkaninfo --summary`: one block per GPU (name, type, driver).
pub fn vulkan_devices(summary: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_devices = false;
    for l in summary.lines() {
        if l.trim_start().starts_with("Devices:") {
            in_devices = true;
            continue;
        }
        if in_devices {
            let t = l.trim();
            if t.is_empty() || t.chars().all(|c| c == '=') {
                continue;
            }
            out.push(t.to_string());
            if out.len() >= 80 {
                break;
            }
        }
    }
    out
}

/// Vulkan layer names (implicit layers get loaded into every game).
pub fn vulkan_layers(summary: &str) -> Vec<String> {
    summary
        .lines()
        .filter_map(|l| {
            l.split_whitespace()
                .next()
                .filter(|w| w.starts_with("VK_LAYER_"))
                .map(str::to_string)
        })
        .collect()
}

/// The last few pacman upgrades of graphics drivers and kernels, with dates.
/// "Halo's first graphics crash came 4 days after NVIDIA 620.73.04 was installed; it ran 3
/// times before that update without driver errors."
pub fn driver_timeline(ev: &crate::advice::Evidence) -> Option<String> {
    let c = crate::advice::driver_context(ev)?;
    let u = c.closest?;
    // A game first played after the update: nothing to compare with.
    if !ev
        .sessions
        .iter()
        .any(|x| x.app_id == ev.app_id && x.start < u.at)
    {
        return None;
    }
    let gap = crate::clock::between(u.at, c.first_crash);
    let when = match gap.as_hours() {
        h if h < 24 => format!("{h} hour{}", if h == 1 { "" } else { "s" }),
        h if h < 48 => "1 day".to_string(),
        h => format!("{} days", h / 24),
    };
    let mut line = format!(
        "Driver timeline: {}'s first graphics crash came {when} after {} {} → {} was installed ({}){}.",
        ev.game_name,
        u.package,
        u.from,
        u.to,
        u.at.strftime("%b %-d"),
        if u.package.starts_with("linux") { ", the kernel's NVIDIA module" } else { "" }
    );
    if let Some(v) = c.version_change.filter(|v| !std::ptr::eq(*v, u)) {
        line.push_str(&format!(
            " Before that crash, the driver version last changed on {} ({} {} → {}).",
            v.at.strftime("%b %-d"),
            v.package,
            v.from,
            v.to
        ));
    }
    if let Some(note) = crate::advice::ran_after_note(&c) {
        line.push(' ');
        line.push_str(&note);
    }
    if let Some(note) = crate::advice::still_crashing_note(ev, &c) {
        line.push(' ');
        line.push_str(&note);
    }
    Some(line)
}

/// The extra sections of a general report: games and their state, the PC check, CachyPlay's
/// self-test, and recent driver updates as a timeline.
pub(super) fn general_sections(paths: &Paths, ctx: Option<&Ctx>) -> String {
    use crate::pccheck::Level;
    let mut s = String::new();
    if let Some(c) = ctx {
        let o = crate::library::overview(paths, Ok(c));
        let light = |l: crate::advice::Light| match l {
            crate::advice::Light::Red => "Not working",
            crate::advice::Light::Yellow => "Trying a fix",
            crate::advice::Light::Green => "Runs fine",
            crate::advice::Light::Grey => "Not sure yet",
        };
        let mut games: Vec<_> = o
            .games
            .iter()
            .filter(|g| g.light != crate::advice::Light::Grey || g.enabled)
            .collect();
        games.sort_by_key(|g| match g.light {
            crate::advice::Light::Red => 0,
            crate::advice::Light::Yellow => 1,
            crate::advice::Light::Green => 2,
            crate::advice::Light::Grey => 3,
        });
        s.push_str("\n## Games\n\n");
        if games.is_empty() {
            s.push_str("No games played lately, and CachyPlay isn't on for any game.\n");
        }
        for g in games {
            s.push_str(&format!(
                "- **{}** (AppID {}): {}{}\n",
                g.name,
                g.app_id,
                g.stage
                    .clone()
                    .unwrap_or_else(|| light(g.light).to_string()),
                if g.enabled {
                    "; CachyPlay is on"
                } else if g.removed_in_steam {
                    "; CachyPlay was removed from its launch options in Steam"
                } else {
                    ""
                }
            ));
        }
    }
    s.push_str(&pc_check_section(ctx));
    let selftest = crate::pccheck::self_test(paths);
    let failing: Vec<_> = selftest.iter().filter(|c| c.level != Level::Ok).collect();
    s.push_str("\n## CachyPlay self-test\n\n");
    if failing.is_empty() {
        s.push_str("CachyPlay is installed and set up correctly.\n");
    }
    for c in failing {
        s.push_str(&format!("- **{}**: {}\n", c.title, c.detail));
    }
    let updates = crate::evidence::read_driver_updates();
    if !updates.is_empty() {
        s.push_str("\n## Recent driver and kernel updates\n\n");
        for u in updates.iter().rev().take(12) {
            s.push_str(&format!(
                "- {}: {} {} → {}\n",
                u.at.strftime("%b %-d %H:%M"),
                u.package,
                u.from,
                u.to
            ));
        }
    }
    s
}

/// Packages that matter for games, from `pacman -Q` output: every graphics driver package (the
/// same list as driver updates), plus Proton, Steam and the usual gaming tools.
pub fn gaming_packages(pacman_q: &str) -> Vec<String> {
    const TOOLS: &[&str] = &[
        "steam",
        "umu-launcher",
        "cachyos-settings",
        "gamemode",
        "lib32-gamemode",
        "mangohud",
        "lib32-mangohud",
        "gamescope",
        "obs-vkcapture",
        "lib32-obs-vkcapture",
        "vulkan-icd-loader",
        "lib32-vulkan-icd-loader",
    ];
    pacman_q
        .lines()
        .filter(|l| {
            let pkg = l.split_whitespace().next().unwrap_or("");
            crate::evidence::is_graphics_package(pkg)
                || pkg.starts_with("proton")
                || pkg.starts_with("vulkan-mesa")
                || pkg.starts_with("lib32-vulkan-mesa")
                || TOOLS.contains(&pkg)
        })
        .map(str::to_string)
        .collect()
}

/// Hardware problems the kernel log shows at every start, in plain words.
pub fn hardware_hints(kernel_log: &str) -> Vec<String> {
    let mut ports: Vec<String> = Vec::new();
    for l in kernel_log.lines() {
        if l.contains("unable to enumerate USB device")
            || l.contains("device not accepting address")
        {
            // "usb usb8-port6: unable to enumerate" or "usb 8-6: device not accepting address"
            let port = l
                .split("usb ")
                .nth(1)
                .and_then(|r| r.split(':').next())
                .map(|p| p.trim_start_matches("usb").replace("-port", "-"))
                .unwrap_or_default();
            if !port.is_empty() && !ports.contains(&port) {
                ports.push(port);
            }
        }
    }
    ports
        .into_iter()
        .map(|p| format!("A USB device on port {p} doesn't start (\"device not accepting address\"). If a controller, headset or receiver isn't working, plug it into a different USB port. If everything works, you can ignore this."))
        .collect()
}

pub(super) fn recent_driver_updates() -> Vec<String> {
    let Ok(log) = fs::read_to_string("/var/log/pacman.log") else {
        return vec![];
    };
    let mut v: Vec<String> = log
        .lines()
        .filter(|l| {
            l.contains("upgraded")
                && ["nvidia", "mesa", "linux-cachyos", "vulkan-"]
                    .iter()
                    .any(|k| l.contains(k))
        })
        .map(|l| l.chars().take(200).collect())
        .collect();
    let start = v.len().saturating_sub(15);
    v.drain(..start);
    v
}

/// Filesystem type and mount options of the folder holding the game (NTFS / noexec traps).
pub(super) fn mount_info(path: &Path) -> serde_json::Value {
    let out = capture(
        "findmnt",
        &["-n", "-o", "FSTYPE,OPTIONS", "-T", &path.to_string_lossy()],
        TOOL_TIMEOUT,
    );
    match out
        .as_deref()
        .map(str::trim)
        .and_then(|l| l.split_once(char::is_whitespace))
    {
        Some((fstype, opts)) => {
            let opts = opts.trim();
            let warn = ["ntfs", "ntfs3", "fuseblk", "exfat", "vfat"].contains(&fstype)
                || opts.split(',').any(|o| o == "noexec");
            json!({ "type": fstype, "options": opts, "warning": warn })
        }
        None => json!(null),
    }
}

/// The PC check, as the window shows it: problems and things worth fixing, or "all passed".
pub fn pc_check_section(ctx: Option<&Ctx>) -> String {
    use crate::pccheck::Level;
    let mut s = String::new();
    let libraries = ctx.map(|c| c.steam.library_folders()).unwrap_or_default();
    let checks = crate::pccheck::pc_checks(&crate::pccheck::Root::system(), &libraries);
    let shown: Vec<_> = checks.iter().filter(|c| c.level != Level::Ok).collect();
    s.push_str("\n## PC check\n\n");
    if shown.is_empty() {
        s.push_str(&format!("All {} checks passed.\n", checks.len()));
    }
    for c in &shown {
        let tag = match c.level {
            Level::Bad => "Problem",
            Level::Warn => "Worth fixing",
            _ => "Note",
        };
        s.push_str(&format!("- {tag}: **{}**. {}\n", c.title, c.detail));
        if let Some(cmd) = &c.command {
            s.push_str(&format!("  Command: `{cmd}`\n"));
        }
    }
    s
}
