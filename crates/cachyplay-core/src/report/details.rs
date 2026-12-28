// SPDX-License-Identifier: GPL-3.0-or-later
//! The detailed parts of a bug report: the graphics card and how its driver is set up, the
//! screens and desktop, the software the game ran on, and the driver's own messages around each
//! crash. Plus a short section for each place the report may go (NVIDIA, CachyOS, the game's
//! developer, CachyPlay on GitHub).
//!
//! Privacy: only named fields are read (an allowlist), never whole command outputs. Serials,
//! UUIDs and the like are never read in the first place; the redactor removes anything that slips
//! into log lines.

use super::*;
use crate::clock::DateTime;
use std::path::Path;

/// Where the system files are read from (tests point these at a fake system).
pub struct Sources {
    pub proc: PathBuf,
    pub sys: PathBuf,
    pub etc: PathBuf,
    pub home: PathBuf,
}

impl Sources {
    pub fn system(paths: &Paths) -> Sources {
        Sources {
            proc: std::env::var_os("CACHYPLAY_PROC_ROOT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/proc")),
            sys: PathBuf::from("/sys"),
            etc: PathBuf::from("/etc"),
            home: paths.home.clone(),
        }
    }
}

fn read(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok()
}

/// "Model: NVIDIA GeForce RTX 5090" style files: the value for one label.
fn field(text: &str, label: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        (k.trim() == label)
            .then(|| v.trim().to_string())
            .filter(|v| !v.is_empty())
    })
}

/* ---------- the graphics card ---------- */

/// What CachyPlay knows about one graphics card.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Card {
    pub model: Option<String>,
    pub generation: Option<String>,
    pub vbios: Option<String>,
    pub memory: Option<String>,
    pub power_limit: Option<String>,
    pub max_clocks: Option<String>,
    pub link_now: Option<String>,
    pub link_max: Option<String>,
}

/// NVIDIA's card generation from its model name.
pub fn nvidia_generation(model: &str) -> Option<&'static str> {
    let m = model.to_ascii_uppercase();
    let rtx =
        |series: &str| m.contains(&format!("RTX {series}")) || m.contains(&format!("RTX{series}"));
    Some(
        if rtx("50") || m.contains("BLACKWELL") || m.contains("RTX PRO 6000") {
            "Blackwell (RTX 50)"
        } else if rtx("40") || m.contains("ADA") {
            "Ada Lovelace (RTX 40)"
        } else if rtx("30") || m.contains("A100") {
            "Ampere (RTX 30)"
        } else if rtx("20") || m.contains("GTX 16") {
            "Turing (RTX 20 / GTX 16)"
        } else {
            return None;
        },
    )
}

/// Blackwell (RTX 50-series) cards, where Xid 109 hangs are a known driver problem.
pub fn is_blackwell(model: &str) -> bool {
    nvidia_generation(model) == Some("Blackwell (RTX 50)")
}

/// `nvidia-smi --query-gpu=… --format=csv,noheader,nounits` for the fields in NVIDIA_SMI_FIELDS.
pub const NVIDIA_SMI_FIELDS: &str = "name,vbios_version,memory.total,power.limit,power.default_limit,clocks.max.graphics,clocks.max.memory,pcie.link.gen.current,pcie.link.gen.max,pcie.link.width.current,pcie.link.width.max";

pub fn parse_nvidia_smi(csv: &str) -> Option<Card> {
    let line = csv.lines().find(|l| !l.trim().is_empty())?;
    let v: Vec<String> = line.split(',').map(|x| x.trim().to_string()).collect();
    if v.len() < 11 {
        return None;
    }
    let ok = |s: &str| !s.is_empty() && !s.starts_with('[') && s != "N/A";
    let get = |i: usize| ok(&v[i]).then(|| v[i].clone());
    let model = get(0);
    Some(Card {
        generation: model
            .as_deref()
            .and_then(nvidia_generation)
            .map(str::to_string),
        model,
        vbios: get(1),
        memory: get(2).map(|m| format!("{m} MiB")),
        power_limit: match (get(3), get(4)) {
            (Some(a), Some(b)) if a != b => Some(format!("{a} W (stock {b} W)")),
            (Some(a), _) => Some(format!("{a} W")),
            _ => None,
        },
        max_clocks: match (get(5), get(6)) {
            (Some(g), Some(m)) => Some(format!("{g} MHz graphics, {m} MHz memory")),
            _ => None,
        },
        link_now: match (get(7), get(9)) {
            (Some(g), Some(w)) => Some(format!("PCIe Gen {g} x{w}")),
            _ => None,
        },
        link_max: match (get(8), get(10)) {
            (Some(g), Some(w)) => Some(format!("PCIe Gen {g} x{w}")),
            _ => None,
        },
    })
}

/// The NVIDIA driver's own description: which module (open or proprietary), its version, the
/// card's model and firmware, and the module options that change how it behaves.
pub fn nvidia_driver(src: &Sources) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(v) = read(&src.proc.join("driver/nvidia/version")) {
        let first = v.lines().next().unwrap_or_default();
        let open = first.contains("Open Kernel Module");
        let version = first
            .split_whitespace()
            .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.contains('.'))
            .unwrap_or("?");
        out.push(format!(
            "NVIDIA driver {version}, {} kernel module",
            if open { "open" } else { "proprietary" }
        ));
    }
    if let Ok(rd) = fs::read_dir(src.proc.join("driver/nvidia/gpus")) {
        for e in rd.flatten() {
            if let Some(info) = read(&e.path().join("information")) {
                if let Some(fw) = field(&info, "GPU Firmware") {
                    out.push(format!("GPU firmware (GSP): {fw}"));
                }
            }
        }
    }
    if let Some(params) = read(&src.proc.join("driver/nvidia/params")) {
        // Only options that change behaviour; nothing that identifies the PC.
        const KEEP: [&str; 7] = [
            "EnableGpuFirmware",
            "DynamicPowerManagement",
            "PreserveVideoMemoryAllocations",
            "EnableS0ixPowerManagement",
            "EnableResizableBar",
            "UsePageAttributeTable",
            "EnableStreamMemOPs",
        ];
        let kept: Vec<String> = params
            .lines()
            .filter_map(|l| l.split_once(':'))
            .filter(|(k, _)| KEEP.contains(&k.trim()))
            .map(|(k, v)| format!("{}={}", k.trim(), v.trim()))
            .collect();
        if !kept.is_empty() {
            out.push(format!("Module options: {}", kept.join(", ")));
        }
    }
    for p in ["modeset", "fbdev"] {
        if let Some(v) = read(&src.sys.join(format!("module/nvidia_drm/parameters/{p}"))) {
            out.push(format!("nvidia_drm.{p}={}", v.trim()));
        }
    }
    out
}

/// The running NVIDIA driver's version, from /proc.
pub fn nvidia_version(src: &Sources) -> Option<String> {
    let v = read(&src.proc.join("driver/nvidia/version"))?;
    v.lines()
        .next()?
        .split_whitespace()
        .find(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit()) && w.contains('.'))
        .map(str::to_string)
}

/// The first NVIDIA card's model, from /proc.
pub fn nvidia_model(src: &Sources) -> Option<String> {
    let rd = fs::read_dir(src.proc.join("driver/nvidia/gpus")).ok()?;
    let mut dirs: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    dirs.sort();
    dirs.iter()
        .find_map(|d| read(&d.join("information")).and_then(|i| field(&i, "Model")))
}

/// Kernel boot options that matter for graphics, and only those (no disk IDs, no paths).
pub fn graphics_cmdline(cmdline: &str) -> Vec<String> {
    const PREFIXES: [&str; 14] = [
        "nvidia",
        "amdgpu.",
        "radeon.",
        "i915.",
        "xe.",
        "iommu",
        "intel_iommu",
        "amd_iommu",
        "pcie_aspm",
        "pci=",
        "mitigations",
        "preempt",
        "nowatchdog",
        "split_lock",
    ];
    cmdline
        .split_whitespace()
        .filter(|t| PREFIXES.iter().any(|p| t.starts_with(p)))
        .map(str::to_string)
        .collect()
}

/// Every graphics card the kernel sees, with the PCIe link it's running at (a card stuck at x4 or
/// Gen 1 explains a lot).
pub fn pci_cards(src: &Sources) -> Vec<String> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(src.sys.join("class/drm")) else {
        return out;
    };
    let root = crate::pccheck::Root(src.sys.parent().map(Path::to_path_buf).unwrap_or_default());
    let known = crate::gpus::list(&root);
    let mut seen = Vec::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let dev = e.path().join("device");
        let Ok(real) = fs::canonicalize(&dev) else {
            continue;
        };
        if seen.contains(&real) {
            continue;
        }
        seen.push(real);
        let vendor = read(&dev.join("vendor")).map(|v| v.trim().to_string());
        let vendor = match vendor.as_deref() {
            Some("0x10de") => "NVIDIA",
            Some("0x1002") => "AMD",
            Some("0x8086") => "Intel",
            _ => "other",
        };
        let driver = fs::read_link(dev.join("driver"))
            .ok()
            .and_then(|l| l.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "no driver".into());
        let link = |what: &str| {
            let speed = read(&dev.join(format!("{what}_link_speed")))?;
            let width = read(&dev.join(format!("{what}_link_width")))?;
            Some(format!("{} x{}", speed.trim(), width.trim()))
        };
        let g = known.iter().find(|g| g.card == name);
        let what = if g.is_some_and(|g| g.integrated) {
            format!("{vendor} integrated graphics, in the processor ({driver})")
        } else {
            format!("{vendor} card ({driver})")
        };
        let screens = match g.map(|g| g.displays.as_slice()) {
            Some([]) => "; drives no screens".to_string(),
            Some(d) => format!("; drives {}", d.join(", ")),
            None => String::new(),
        };
        out.push(match (link("current"), link("max")) {
            (Some(now), Some(max)) => format!("{what}: link {now} (max {max}){screens}"),
            _ => format!("{what}{screens}"),
        });
    }
    out.sort();
    out
}

fn cpu_and_memory(src: &Sources) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(cpu) = read(&src.proc.join("cpuinfo")).and_then(|c| field(&c, "model name")) {
        out.push(format!("CPU: {cpu}"));
    }
    if let Some(kb) = read(&src.proc.join("meminfo"))
        .and_then(|m| field(&m, "MemTotal"))
        .and_then(|v| v.split_whitespace().next()?.parse::<u64>().ok())
    {
        out.push(format!(
            "Memory: {} GB",
            (kb as f64 / 1024.0 / 1024.0).round()
        ));
    }
    out
}

/// Whether clock or voltage changes are saved in LACT or nvidia-settings. Only whether, never
/// the file itself.
pub fn tuning_tools(src: &Sources) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(c) = read(&src.etc.join("lact/config.yaml")) {
        let changed = [
            "clocks_configuration",
            "gpu_clock_offsets",
            "voltage_offset",
            "power_cap",
            "max_core_clock",
        ]
        .iter()
        .any(|k| c.contains(k));
        out.push(if changed {
            "LACT has clock, voltage or power changes saved".into()
        } else {
            "LACT is installed, with no clock or voltage changes saved".into()
        });
    }
    if let Some(c) = read(&src.home.join(".nvidia-settings-rc")) {
        if c.contains("ClockOffset") || c.contains("GPUOverclocking") {
            out.push("nvidia-settings has clock offsets saved".into());
        }
    }
    out
}

/// "PCIe Gen 5 x8" → (5, 8).
fn gen_width(link: &str) -> Option<(u32, u32)> {
    let gen = link
        .split("Gen ")
        .nth(1)?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    let width = link.rsplit('x').next()?.trim().parse().ok()?;
    Some((gen, width))
}

/// The card's PCIe connection in words. The speed (Gen) drops when the card is idle; the number
/// of lanes doesn't, so fewer lanes than the card supports is a real finding.
pub fn link_line(now: &str, max: &str) -> String {
    match (gen_width(now), gen_width(max)) {
        (Some((g, w)), Some((_, wmax))) if w < wmax => format!(
            "**Connection: {now}, but the card supports x{wmax}.** The number of lanes doesn't drop when the card is idle, so the slot is giving it fewer: usually an M.2 drive shares lanes with that slot, or the card is in a second slot (the motherboard's manual says which). Gen {g} x{w} has about the bandwidth of Gen {} x{wmax}, so it costs a little performance and doesn't cause crashes.",
            g.saturating_sub(1)
        ),
        _ if now == max => format!("Connection: {now}"),
        _ => format!("Connection: {now} right now (up to {max}; the speed drops when the card is idle)"),
    }
}

pub fn hardware_section(src: &Sources, smi: Option<&str>) -> (String, Option<Card>) {
    let card = smi.and_then(parse_nvidia_smi);
    let mut lines: Vec<String> = Vec::new();
    if let Some(c) = &card {
        let mut first = c.model.clone().unwrap_or_else(|| "NVIDIA card".into());
        if let Some(g) = &c.generation {
            first.push_str(&format!(" ({g})"));
        }
        lines.push(format!("Card: {first}"));
        for (label, v) in [
            ("VBIOS", &c.vbios),
            ("Video memory", &c.memory),
            ("Power limit", &c.power_limit),
            ("Highest clocks", &c.max_clocks),
        ] {
            if let Some(v) = v {
                lines.push(format!("{label}: {v}"));
            }
        }
        if let (Some(now), Some(max)) = (&c.link_now, &c.link_max) {
            lines.push(link_line(now, max));
        }
    }
    lines.extend(nvidia_driver(src));
    lines.extend(pci_cards(src));
    let boot = read(&src.proc.join("cmdline"))
        .map(|c| graphics_cmdline(&c))
        .unwrap_or_default();
    lines.push(if boot.is_empty() {
        "Kernel boot options for graphics: none".into()
    } else {
        format!("Kernel boot options for graphics: {}", boot.join(" "))
    });
    lines.extend(tuning_tools(src));
    lines.extend(cpu_and_memory(src));
    let mut s = String::from("\n## Hardware and driver\n\n");
    for l in lines {
        s.push_str(&format!("- {l}\n"));
    }
    (s, card)
}

/* ---------- screens and desktop ---------- */

#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    pub name: String,
    pub mode: String,
    pub vrr: Option<String>,
    pub hdr: Option<bool>,
    pub scale: Option<f64>,
    pub main: bool,
    pub model: Option<String>,
}

/// `kscreen-doctor -j`: the enabled screens. Serials and IDs are never read.
pub fn parse_kscreen(json: &str) -> Vec<Screen> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return vec![];
    };
    let mut out = Vec::new();
    for o in v["outputs"].as_array().into_iter().flatten() {
        if o["enabled"].as_bool() != Some(true) || o["connected"].as_bool() == Some(false) {
            continue;
        }
        let current = o["currentModeId"]
            .as_str()
            .map(str::to_string)
            .or_else(|| o["currentModeId"].as_i64().map(|i| i.to_string()));
        let mode = o["modes"].as_array().into_iter().flatten().find(|m| {
            m["id"]
                .as_str()
                .map(str::to_string)
                .or_else(|| m["id"].as_i64().map(|i| i.to_string()))
                == current
        });
        let mode = mode
            .map(|m| {
                let (w, h) = (
                    m["size"]["width"].as_i64().unwrap_or(0),
                    m["size"]["height"].as_i64().unwrap_or(0),
                );
                let hz = m["refreshRate"].as_f64().unwrap_or(0.0);
                format!("{w}×{h} at {} Hz", (hz * 100.0).round() / 100.0)
            })
            .unwrap_or_else(|| "mode unknown".into());
        let vrr = o["vrrPolicy"].as_i64().map(|p| match p {
            0 => "never".to_string(),
            1 => "always".to_string(),
            _ => "automatic".to_string(),
        });
        out.push(Screen {
            name: o["name"].as_str().unwrap_or("?").to_string(),
            mode,
            vrr,
            hdr: o["hdr"].as_bool(),
            scale: o["scale"].as_f64(),
            main: o["priority"].as_i64() == Some(1),
            model: o["model"]
                .as_str()
                .map(str::to_string)
                .filter(|m| !m.is_empty()),
        });
    }
    out.sort_by_key(|s| (!s.main, s.name.clone()));
    out
}

/// `xrandr --current` on X11: connected screens and their current mode.
pub fn parse_xrandr(text: &str) -> Vec<Screen> {
    let mut out: Vec<Screen> = Vec::new();
    for l in text.lines() {
        if l.contains(" connected") {
            let name = l.split_whitespace().next().unwrap_or("?").to_string();
            out.push(Screen {
                name,
                mode: "mode unknown".into(),
                vrr: None,
                hdr: None,
                scale: None,
                main: l.contains(" primary "),
                model: None,
            });
        } else if l.starts_with("   ") && l.contains('*') {
            if let Some(last) = out.last_mut() {
                let mut parts = l.split_whitespace();
                let size = parts.next().unwrap_or("?").replace('x', "×");
                let hz = parts
                    .find(|p| p.contains('*'))
                    .unwrap_or("?")
                    .trim_end_matches(['*', '+']);
                last.mode = format!("{size} at {hz} Hz");
            }
        }
    }
    out
}

/// The version in `pacman -Q <package>`: "plasma-workspace 1:6.5.4-1" → "6.5.4". None when it isn't
/// installed ("error: package 'kwin' was not found").
pub fn package_version<'a>(line: &'a str, package: &str) -> Option<&'a str> {
    let mut words = line.split_whitespace();
    let version = words.next().filter(|w| *w == package).and(words.next())?;
    let version = version.split_once(':').map_or(version, |(_, v)| v);
    version.split('-').next()
}

pub fn screens_section(screens: &[Screen], desktop: &[String], with_models: bool) -> String {
    let mut s = String::from("\n## Screens and desktop\n\n");
    if screens.is_empty() {
        s.push_str("- Screens: couldn't be read\n");
    } else {
        s.push_str(&format!(
            "- {} screen{} in use:\n",
            screens.len(),
            if screens.len() == 1 { "" } else { "s" }
        ));
        for sc in screens {
            let mut bits = vec![sc.mode.clone()];
            bits.push(match &sc.vrr {
                Some(v) => format!("variable refresh {v}"),
                None => "variable refresh not reported".into(),
            });
            bits.push(match sc.hdr {
                Some(true) => "HDR on".into(),
                Some(false) => "HDR off".into(),
                None => "HDR not reported".into(),
            });
            if let Some(sc) = sc.scale.filter(|x| (*x - 1.0).abs() > 0.01) {
                bits.push(format!("scale {sc}"));
            }
            let model = if with_models {
                sc.model
                    .as_ref()
                    .map(|m| format!(" ({m})"))
                    .unwrap_or_default()
            } else {
                String::new()
            };
            s.push_str(&format!(
                "  - {}{model}{}: {}\n",
                sc.name,
                if sc.main { ", main screen" } else { "" },
                bits.join(", ")
            ));
        }
    }
    for d in desktop {
        s.push_str(&format!("- {d}\n"));
    }
    s
}

/* ---------- the software the game ran on ---------- */

/// DXVK and VKD3D-Proton versions, from what a Proton log says.
pub fn layer_versions(proton_log: &str) -> Vec<String> {
    let mut out = Vec::new();
    for l in proton_log.lines().take(4000) {
        let lower = l.to_ascii_lowercase();
        if out.iter().all(|o: &String| !o.starts_with("DXVK")) && lower.contains("info:  dxvk: v") {
            if let Some(v) = l.split("DXVK: ").nth(1) {
                out.push(format!("DXVK {}", v.trim()));
            }
        }
        if out.iter().all(|o: &String| !o.starts_with("VKD3D"))
            && lower.contains("vkd3d-proton")
            && lower.contains(" v")
        {
            if let Some(v) = l
                .split_whitespace()
                .find(|w| w.starts_with('v') && w[1..].starts_with(|c: char| c.is_ascii_digit()))
            {
                out.push(format!("VKD3D-Proton {v}"));
            }
        }
    }
    out
}

/// The Proton folder's own version file ("1733265492 proton-9.0-4").
pub fn proton_build(tool_dir: &Path) -> Option<String> {
    read(&tool_dir.join("version")).and_then(|v| v.split_whitespace().last().map(str::to_string))
}

/// Steam client build, from its manifest.
pub fn steam_client(steam_root: &Path) -> Option<String> {
    let m = read(&steam_root.join("package/steam_client_ubuntu12.manifest"))?;
    m.lines()
        .find(|l| l.trim_start().starts_with("\"version\""))
        .and_then(|l| l.split('"').nth(3))
        .map(str::to_string)
}

/// Settings Steam itself gives every game (shader caches, its overlay and Fossilize layers, crash
/// reports), as opposed to those from CachyPlay or the game's launch options.
const STEAM_OWN: [&str; 10] = [
    "MESA_",
    "__GL_SHADER_DISK_CACHE",
    "DXVK_STATE_CACHE_PATH",
    "ENABLE_VK_LAYER_VALVE_",
    "PROTON_CRASH_REPORT_DIR",
    "SDL_JOYSTICK_HIDAPI_STEAMXBOX",
    "STEAM_",
    "SteamGameId",
    "SteamAppId",
    "VKD3D_SHADER_CACHE_PATH",
];

/// Split what a start received into (set by Steam itself, from CachyPlay and the launch options).
/// A name the person wrote in the game's launch options is theirs, whatever it is.
pub fn split_received(settings: &[String], launch_options: &str) -> (Vec<String>, Vec<String>) {
    let mine: Vec<&str> = launch_options
        .split_whitespace()
        .filter_map(|w| w.split_once('=').map(|(k, _)| k))
        .collect();
    settings.iter().cloned().partition(|kv| {
        let name = kv.split_once('=').map_or(kv.as_str(), |(k, _)| k);
        !mine.contains(&name) && STEAM_OWN.iter().any(|p| name.starts_with(p))
    })
}

/* ---------- the driver's own messages around a crash ---------- */

/// Kernel lines worth reading next to a crash: the graphics driver, PCIe errors, the memory
/// killer, machine checks and thermal events.
pub fn interesting_kernel_line(l: &str) -> bool {
    const WORDS: [&str; 16] = [
        "NVRM",
        "nvidia",
        "amdgpu",
        "i915",
        " xe ",
        "[drm",
        "GSP",
        "AER",
        "pcieport",
        "Out of memory",
        "oom-kill",
        "Machine check",
        "mce:",
        "thermal",
        "throttl",
        "hung_task",
    ];
    WORDS.iter().any(|w| l.contains(w))
}

/// Which kind of other trouble a line is, if any (shown as "Also in that window: …").
pub fn other_trouble(l: &str) -> Option<&'static str> {
    if l.contains("AER") || l.contains("pcieport") {
        Some("PCIe errors")
    } else if l.contains("Out of memory") || l.contains("oom-kill") {
        Some("the memory killer")
    } else if l.contains("Machine check") || l.contains("mce:") {
        Some("CPU machine checks")
    } else if l.contains("thermal") || l.contains("throttl") {
        Some("thermal throttling")
    } else {
        None
    }
}

/// The time at the start of a `journalctl -o short-iso` line.
fn line_time(l: &str) -> Option<DateTime> {
    let first = l.split_whitespace().next()?;
    let ts: jiff::Timestamp = first.parse().ok().or_else(|| {
        // "2026-12-05T08:59:31-0800": jiff wants a colon in the offset.
        let (head, off) = first.split_at(first.len().checked_sub(5)?);
        format!("{head}{}:{}", &off[..3], &off[3..]).parse().ok()
    })?;
    Some(jiff::tz::TimeZone::system().to_datetime(ts))
}

/// The kernel's lines from 30 seconds before each crash to 30 seconds after, without repeats.
pub fn crash_window(logs: &[&str], crashes: &[DateTime]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in logs {
        for l in text.lines() {
            let Some(t) = line_time(l) else { continue };
            let near = crashes
                .iter()
                .any(|c| crate::clock::between(*c, t).as_secs().abs() <= 30);
            if near && interesting_kernel_line(l) && !out.iter().any(|o| o == l) {
                out.push(l.to_string());
            }
        }
    }
    out
}

pub fn crash_window_section(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let mut s = String::from("\n## The driver's own messages around the crashes\n\nFrom 30 seconds before each crash to 30 seconds after (newest crashes last; the full kernel log is attached).\n\n");
    let mut trouble: Vec<&str> = lines.iter().filter_map(|l| other_trouble(l)).collect();
    trouble.sort();
    trouble.dedup();
    if !trouble.is_empty() {
        s.push_str(&format!(
            "**Also in that window: {}.** These can cause a crash on their own.\n\n",
            trouble.join(", ")
        ));
    }
    if lines
        .iter()
        .any(|l| l.contains("KGSP") || l.contains("GSP"))
    {
        s.push_str("The GPU firmware (GSP) reported a problem at the same moment.\n\n");
    }
    s.push_str("```\n");
    for l in lines
        .iter()
        .rev()
        .take(60)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("```\n");
    s
}

/* ---------- a section for each place the report may go ---------- */

/// What every destination section is built from.
pub struct Facts<'a> {
    pub game: Option<&'a str>,
    pub app_id: Option<&'a str>,
    pub build: Option<String>,
    pub card: Option<&'a Card>,
    pub driver: Vec<String>,
    pub kernel: String,
    pub distro: String,
    pub desktop: String,
    pub proton: Option<String>,
    pub layers: Vec<String>,
    pub symptom: String,
    pub xid_lines: Vec<String>,
    pub screens: Vec<String>,
    pub tried: Vec<String>,
    pub packages: Vec<String>,
}

pub fn destinations(f: &Facts) -> Vec<(&'static str, String)> {
    let card = f
        .card
        .and_then(|c| c.model.clone())
        .unwrap_or_else(|| "graphics card not read".into());
    let game = f.game.unwrap_or("a game");
    let list = |items: &[String]| items.iter().map(|i| format!("- {i}\n")).collect::<String>();
    let mut out = Vec::new();

    let mut nvidia = format!(
        "# For NVIDIA (forums.developer.nvidia.com, Linux category)\n\n**{game}: {}**\n\n- GPU: {card}\n{}- Kernel: {}\n- Distro: {}{}\n",
        f.symptom,
        list(&f.driver),
        f.kernel,
        f.distro,
        if f.desktop.is_empty() { String::new() } else { format!(", {}", f.desktop) }
    );
    if let Some(p) = &f.proton {
        nvidia.push_str(&format!(
            "- Run through: {p}{}\n",
            if f.layers.is_empty() {
                String::new()
            } else {
                format!(" ({})", f.layers.join(", "))
            }
        ));
    }
    if !f.screens.is_empty() {
        nvidia.push_str(&format!("- Screens: {}\n", f.screens.join("; ")));
    }
    if !f.tried.is_empty() {
        nvidia.push_str(&format!("\nAlready tried:\n{}", list(&f.tried)));
    }
    if !f.xid_lines.is_empty() {
        nvidia.push_str("\nDriver messages:\n\n```\n");
        for l in &f.xid_lines {
            nvidia.push_str(l);
            nvidia.push('\n');
        }
        nvidia.push_str("```\n");
    }
    nvidia.push_str("\nAttach nvidia-bug-report.log.gz (run `sudo nvidia-bug-report.sh` right after a crash, before rebooting) and this CachyPlay report.\n");
    out.push(("05-for-nvidia.md", nvidia));

    let mut cachyos = format!(
        "# For CachyOS (forum or GitHub)\n\n**{game}: {}**\n\n- Kernel: {}\n- GPU: {card}\n{}",
        f.symptom,
        f.kernel,
        list(&f.driver)
    );
    if !f.packages.is_empty() {
        cachyos.push_str(&format!(
            "\nRecent kernel and driver updates:\n{}",
            list(&f.packages)
        ));
    }
    out.push(("06-for-cachyos.md", cachyos));

    let mut dev = format!(
        "# For the game's developer (Steam discussions or their Discord)\n\n**{game} on Linux (Proton): {}**\n\n",
        f.symptom
    );
    if let Some(id) = f.app_id {
        dev.push_str(&format!("- Steam AppID: {id}\n"));
    }
    if let Some(b) = &f.build {
        dev.push_str(&format!("- Game build: {b}\n"));
    }
    if let Some(p) = &f.proton {
        dev.push_str(&format!("- Proton: {p}\n"));
    }
    dev.push_str(&format!("- GPU: {card}\n{}", list(&f.driver)));
    if !f.tried.is_empty() {
        dev.push_str(&format!("\nAlready tried:\n{}", list(&f.tried)));
    }
    out.push(("07-for-the-developer.md", dev));

    out.push((
        "08-for-github.md",
        format!(
            "# For CachyPlay (github.com, Issues)\n\n**{}**\n\nEverything is in 00-summary.md and the files next to it. Attach the whole .zip.\n",
            f.game.map(|g| format!("{g}: {}", f.symptom)).unwrap_or_else(|| f.symptom.clone())
        ),
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_system() -> (tempfile::TempDir, Sources) {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        let w = |p: &str, s: &str| {
            let f = r.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, s).unwrap();
        };
        w("proc/driver/nvidia/version", "NVRM version: NVIDIA UNIX Open Kernel Module for x86_64  580.105.08  Release Build  (builder@host)  Tue Nov  4 2025\nGCC version:  gcc version 15.2.1\n");
        w(
            "proc/driver/nvidia/gpus/0000:01:00.0/information",
            "Model: \t\t NVIDIA GeForce RTX 5090\nIRQ:   \t\t 190\nGPU UUID: \t GPU-6f1e2a3b-1111-2222-3333-444455556666\nVideo BIOS: \t 98.02.2e.00.0a\nBus Type: \t PCIe\nGPU PDI: \t 0x1a2b3c4d5e6f7788\nGPU Firmware: \t 580.105.08\nBus Location: \t 0000:01:00.0\n",
        );
        w(
            "proc/driver/nvidia/params",
            "ResmanDebugLevel: 4294967295\nEnableGpuFirmware: 18\nRegistryDwords: \"secret-ish\"\nPreserveVideoMemoryAllocations: 1\nDynamicPowerManagement: 3\n",
        );
        w("sys/module/nvidia_drm/parameters/modeset", "Y\n");
        w("sys/module/nvidia_drm/parameters/fbdev", "Y\n");
        w(
            "proc/cmdline",
            "BOOT_IMAGE=/vmlinuz-linux-cachyos root=UUID=3c2f9a51-7d0e-4b8a-9f1c-2e6d5a4b3c21 rw quiet splash nvidia-drm.modeset=1 nowatchdog cryptdevice=PARTUUID=aa11:root\n",
        );
        w("proc/cpuinfo", "processor\t: 0\nmodel name\t: AMD Ryzen 7 9800X3D 8-Core Processor\nserial\t: 0xDEADBEEF\n");
        w(
            "proc/meminfo",
            "MemTotal:       65536000 kB\nMemFree: 1 kB\n",
        );
        w(
            "etc/lact/config.yaml",
            "gpus:\n  10DE:2B85-GPU-6f1e:\n    gpu_clock_offsets:\n      0: 200\n",
        );
        let s = Sources {
            proc: r.join("proc"),
            sys: r.join("sys"),
            etc: r.join("etc"),
            home: r.join("home"),
        };
        (t, s)
    }

    #[test]
    fn the_card_and_driver_are_described_without_anything_that_identifies_the_pc() {
        let (_t, src) = fake_system();
        let smi = "NVIDIA GeForce RTX 5090, 98.02.2E.00.0A, 32607, 600.00, 575.00, 3090, 14001, 2, 5, 16, 16\n";
        let (text, card) = hardware_section(&src, Some(smi));
        let card = card.unwrap();
        assert_eq!(card.generation.as_deref(), Some("Blackwell (RTX 50)"));
        for want in [
            "Card: NVIDIA GeForce RTX 5090 (Blackwell (RTX 50))",
            "VBIOS: 98.02.2E.00.0A",
            "Video memory: 32607 MiB",
            "Power limit: 600.00 W (stock 575.00 W)",
            "PCIe Gen 2 x16 right now (up to PCIe Gen 5 x16",
            "NVIDIA driver 580.105.08, open kernel module",
            "GPU firmware (GSP): 580.105.08",
            "EnableGpuFirmware=18",
            "PreserveVideoMemoryAllocations=1",
            "nvidia_drm.modeset=Y",
            "Kernel boot options for graphics: nvidia-drm.modeset=1 nowatchdog",
            "LACT has clock, voltage or power changes saved",
            "CPU: AMD Ryzen 7 9800X3D",
            "Memory: 63 GB",
        ] {
            assert!(text.contains(want), "missing {want:?} in:\n{text}");
        }
        for never in [
            "6f1e2a3b",
            "0x1a2b3c4d",
            "3c2f9a51",
            "PARTUUID",
            "RegistryDwords",
            "secret-ish",
            "DEADBEEF",
            "builder@host",
            "Bus Location",
            "ResmanDebugLevel",
        ] {
            assert!(!text.contains(never), "{never:?} must not be in:\n{text}");
        }
    }

    #[test]
    fn screens_come_from_kscreen_without_serials() {
        let j = r#"{"outputs":[
            {"name":"DP-5","enabled":true,"connected":true,"priority":1,"currentModeId":"3","vrrPolicy":0,"hdr":false,"scale":1,
             "model":"PG27AQDP","serialNumber":"MY-SERIAL-123","edidHash":"abc","modes":[{"id":"3","size":{"width":2560,"height":1440},"refreshRate":479.99}]},
            {"name":"DP-1","enabled":true,"connected":true,"priority":3,"currentModeId":"1","modes":[{"id":"1","size":{"width":2560,"height":720},"refreshRate":60.0}]},
            {"name":"HDMI-A-1","enabled":false,"connected":true,"modes":[]}]}"#;
        let s = parse_kscreen(j);
        assert_eq!(s.len(), 2);
        assert!(s[0].main && s[0].name == "DP-5");
        let text = screens_section(&s, &["Plasma 6.5.3".into()], false);
        assert!(text.contains("2 screens in use"), "{text}");
        assert!(
            text.contains(
                "DP-5, main screen: 2560×1440 at 479.99 Hz, variable refresh never, HDR off"
            ),
            "{text}"
        );
        assert!(text.contains("DP-1: 2560×720 at 60 Hz"), "{text}");
        assert!(
            !text.contains("PG27AQDP") && !text.contains("MY-SERIAL"),
            "{text}"
        );
        assert!(
            screens_section(&s, &[], true).contains("PG27AQDP"),
            "model only when chosen"
        );
        let x = parse_xrandr("Screen 0: minimum 8\nDP-0 connected primary 2560x1440+0+0\n   2560x1440    239.97*+  143.97\nHDMI-0 disconnected\n");
        assert_eq!(x[0].mode, "2560×1440 at 239.97 Hz");
    }

    #[test]
    fn kernel_lines_around_a_crash_are_picked_and_trouble_is_named() {
        let at = |s: &str| s.parse::<DateTime>().unwrap();
        let tz = jiff::tz::TimeZone::system();
        let iso = |s: &str| {
            tz.to_ambiguous_zoned_datetime(at(s))
                .compatible()
                .unwrap()
                .timestamp()
                .to_string()
        };
        let log = format!(
            "{} Darrtah kernel: NVRM: Xid (PCI:0000:01:00): 109, pid=4242, name=HaloInfinite.ex, Ch 00000010, errorString CTX SWITCH TIMEOUT\n\
             {} Darrtah kernel: NVRM: nvAssertFailed: Assertion failed @ kernel_gsp.c:4100 (KGSP)\n\
             {} Darrtah kernel: pcieport 0000:00:01.1: AER: Corrected error received\n\
             {} Darrtah kernel: usb 1-2: new device\n\
             {} Darrtah kernel: NVRM: Xid 13 long before\n",
            iso("2026-12-05T08:59:31"),
            iso("2026-12-05T08:59:32"),
            iso("2026-12-05T08:59:40"),
            iso("2026-12-05T08:59:33"),
            iso("2026-12-05T08:50:00"),
        );
        let lines = crash_window(&[&log], &[at("2026-12-05T08:59:30")]);
        assert_eq!(lines.len(), 3, "{lines:?}");
        let s = crash_window_section(&lines);
        assert!(s.contains("Also in that window: PCIe errors"), "{s}");
        assert!(s.contains("GPU firmware (GSP) reported a problem"), "{s}");
        assert!(crash_window_section(&[]).is_empty());
    }

    #[test]
    fn versions_come_from_the_proton_log() {
        let log = "info:  Game: HaloInfinite.exe\ninfo:  DXVK: v2.7.1-gd2ab\n2890.1:0118:fixme:vkd3d-proton v2.14.1 (build x)\n";
        assert_eq!(
            layer_versions(log),
            vec!["DXVK v2.7.1-gd2ab", "VKD3D-Proton v2.14.1"]
        );
    }

    #[test]
    fn each_destination_gets_its_own_section() {
        let card = Card {
            model: Some("NVIDIA GeForce RTX 5090".into()),
            ..Default::default()
        };
        let f = Facts {
            game: Some("Halo Infinite"),
            app_id: Some("1240440"),
            build: Some("20718213".into()),
            card: Some(&card),
            driver: vec!["NVIDIA driver 580.105.08, open kernel module".into()],
            kernel: "6.17.9-2-cachyos".into(),
            distro: "CachyOS".into(),
            desktop: "KDE Wayland".into(),
            proton: Some("GE-Proton11-14".into()),
            layers: vec!["VKD3D-Proton v2.14.1".into()],
            symptom: "GPU hang (NVIDIA Xid 109, CTX SWITCH TIMEOUT)".into(),
            xid_lines: vec!["NVRM: Xid 109".into()],
            screens: vec!["DP-5 2560×1440 at 480 Hz".into()],
            tried: vec!["Removed texture DLC: still crashed".into()],
            packages: vec![],
        };
        let d = destinations(&f);
        let names: Vec<_> = d.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names,
            [
                "05-for-nvidia.md",
                "06-for-cachyos.md",
                "07-for-the-developer.md",
                "08-for-github.md"
            ]
        );
        assert!(
            d[0].1.contains("nvidia-bug-report.sh")
                && d[0].1.contains("Xid 109")
                && d[0].1.contains("DP-5")
        );
        assert!(d[2].1.contains("Steam AppID: 1240440") && d[2].1.contains("Game build: 20718213"));
    }

    #[test]
    fn fewer_pcie_lanes_is_a_finding_and_idle_speed_is_not() {
        let narrow = link_line("PCIe Gen 5 x8", "PCIe Gen 5 x16");
        assert!(
            narrow.contains("supports x16") && narrow.contains("M.2"),
            "{narrow}"
        );
        assert!(narrow.contains("Gen 4 x16"), "{narrow}");
        let idle = link_line("PCIe Gen 1 x16", "PCIe Gen 5 x16");
        assert!(
            idle.contains("speed drops when the card is idle") && !idle.contains("M.2"),
            "{idle}"
        );
        assert_eq!(
            link_line("PCIe Gen 5 x16", "PCIe Gen 5 x16"),
            "Connection: PCIe Gen 5 x16"
        );
    }

    #[test]
    fn steams_own_settings_are_listed_apart() {
        let got: Vec<String> = [
            "MESA_SHADER_CACHE_MAX_SIZE=5G",
            "__NV_PRIME_RENDER_OFFLOAD=1",
            "DXVK_STATE_CACHE_PATH=/x",
            "ENABLE_VK_LAYER_VALVE_steam_overlay_1=1",
            "MESA_LOADER_DRIVER_OVERRIDE=zink",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let (steam, ours) = split_received(&got, "MESA_LOADER_DRIVER_OVERRIDE=zink %command%");
        assert_eq!(
            steam,
            [
                "MESA_SHADER_CACHE_MAX_SIZE=5G",
                "DXVK_STATE_CACHE_PATH=/x",
                "ENABLE_VK_LAYER_VALVE_steam_overlay_1=1"
            ]
        );
        assert_eq!(
            ours,
            [
                "__NV_PRIME_RENDER_OFFLOAD=1",
                "MESA_LOADER_DRIVER_OVERRIDE=zink"
            ]
        );
    }

    #[test]
    fn generations() {
        assert!(is_blackwell("NVIDIA GeForce RTX 5070 Ti"));
        assert!(!is_blackwell("NVIDIA GeForce RTX 4090"));
        assert_eq!(
            nvidia_generation("NVIDIA GeForce RTX 3080"),
            Some("Ampere (RTX 30)")
        );
    }

    #[test]
    fn versions_from_pacman() {
        let v = |line| package_version(line, "plasma-workspace");
        assert_eq!(v("plasma-workspace 6.5.4-1\n"), Some("6.5.4"));
        assert_eq!(v("plasma-workspace 1:6.5.4-1.1\n"), Some("6.5.4"));
        assert_eq!(v("error: package 'plasma-workspace' was not found\n"), None);
        assert_eq!(v(""), None);
    }
}
