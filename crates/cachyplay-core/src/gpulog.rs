// SPDX-License-Identifier: GPL-3.0-or-later
//! The graphics card's temperature, power and clock speeds every 2 seconds while a game runs,
//! so a bug report can say "the card was cool and steady when it hung" without the player running
//! anything in a terminal. NVIDIA through `nvidia-smi`, AMD through the kernel's sensor files.
//! Best effort: if neither is available, nothing is recorded and the game isn't affected.

use crate::clock::DateTime;
use crate::paths::Paths;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const KEEP: usize = 20;
const SAMPLE_SECS: u64 = 2;
/// Without stdbuf, nvidia-smi is started once per sample, so less often.
const FALLBACK_SECS: u64 = 5;
/// Recording stops after 6 hours of one game.
const MAX_RECORD: std::time::Duration = std::time::Duration::from_secs(6 * 3600);
const HEADER: &str = "timestamp, temperature.gpu, power.draw [W], clocks.current.graphics [MHz], clocks.current.memory [MHz], memory.used [MiB], memory.total [MiB]\n";
const TS: &str = "%Y/%m/%d %H:%M:%S%.3f";

pub struct Recorder {
    stop: Arc<AtomicBool>,
}

impl Recorder {
    pub fn stop(self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub fn dir(paths: &Paths) -> PathBuf {
    paths.state.join("gpu-logs")
}

fn file_for(paths: &Paths, app_id: &str, started_at: &str) -> PathBuf {
    let stamp: String = started_at
        .chars()
        .take(19)
        .map(|c| if c == ':' { '-' } else { c })
        .collect();
    dir(paths).join(format!("{app_id}-{stamp}.csv"))
}

fn prune(paths: &Paths) {
    let mut files: Vec<PathBuf> = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .collect();
    // Oldest first, whichever game: the name is the game's number, then when it started.
    files.sort_by_cached_key(|f| {
        let name = f
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        name.split_once('-')
            .map(|(_, at)| at.to_string())
            .unwrap_or(name)
    });
    if files.len() > KEEP {
        for f in &files[..files.len() - KEEP] {
            let _ = fs::remove_file(f);
        }
    }
}

fn on_path(cmd: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
        .unwrap_or(false)
}

/// Start recording for one game start. Returns None when there's nothing to read the card with.
pub fn start(paths: &Paths, app_id: &str, started_at: &str) -> Option<Recorder> {
    if std::env::var_os("CACHYPLAY_NO_GPU_LOG").is_some() {
        return None;
    }
    let _ = fs::create_dir_all(dir(paths));
    prune(paths);
    let path = file_for(paths, app_id, started_at);
    let gpus = crate::gpus::list(&crate::pccheck::Root::system());
    let card = gpus
        .iter()
        .find(|g| !g.integrated)
        .or(gpus.first())?
        .clone();
    let stop = Arc::new(AtomicBool::new(false));
    if card.vendor == "nvidia" && on_path("nvidia-smi") {
        // One nvidia-smi in loop mode, its output piped through this thread into the file. If
        // the launch helper goes away (even killed), the pipe closes and nvidia-smi ends at its
        // next sample, so nothing is left running. stdbuf makes it hand over each line at once,
        // so the last samples before a hang aren't stuck in a buffer.
        let flag = stop.clone();
        let fields = "--query-gpu=timestamp,temperature.gpu,power.draw,clocks.gr,clocks.mem,memory.used,memory.total";
        std::thread::Builder::new()
            .name("gpulog".into())
            .spawn(move || {
                let Ok(mut f) = fs::File::create(&path) else {
                    return;
                };
                let _ = f.write_all(HEADER.as_bytes());
                let looped = on_path("stdbuf")
                    .then(|| {
                        Command::new("stdbuf")
                            .args([
                                "-oL",
                                "nvidia-smi",
                                fields,
                                "--format=csv,noheader",
                                "--id=0",
                            ])
                            .arg(format!("--loop-ms={}", SAMPLE_SECS * 1000))
                            .stdin(Stdio::null())
                            .stdout(Stdio::piped())
                            .stderr(Stdio::null())
                            .spawn()
                            .ok()
                    })
                    .flatten();
                if let Some(mut child) = looped {
                    let started = std::time::Instant::now();
                    if let Some(out) = child.stdout.take() {
                        use std::io::BufRead;
                        for line in std::io::BufReader::new(out).lines() {
                            let Ok(line) = line else { break };
                            let _ = f.write_all(format!("{line}\n").as_bytes());
                            if flag.load(Ordering::Relaxed) || started.elapsed() >= MAX_RECORD {
                                break;
                            }
                        }
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                // No stdbuf: one short query at a time, less often.
                let started = std::time::Instant::now();
                while !flag.load(Ordering::Relaxed) && started.elapsed() < MAX_RECORD {
                    if let Ok(out) = Command::new("nvidia-smi")
                        .args([fields, "--format=csv,noheader", "--id=0"])
                        .stdin(Stdio::null())
                        .stderr(Stdio::null())
                        .output()
                    {
                        let _ = f.write_all(&out.stdout);
                    }
                    std::thread::sleep(std::time::Duration::from_secs(FALLBACK_SECS));
                }
            })
            .ok()?;
        return Some(Recorder { stop });
    }
    // AMD (and Intel cards with hwmon): read the sensor files ourselves.
    let device = Path::new("/sys/class/drm").join(&card.card).join("device");
    let hw = fs::read_dir(device.join("hwmon"))
        .ok()?
        .flatten()
        .next()?
        .path();
    let flag = stop.clone();
    std::thread::Builder::new()
        .name("gpulog".into())
        .spawn(move || {
            let Ok(mut f) = fs::File::create(&path) else {
                return;
            };
            let _ = f.write_all(HEADER.as_bytes());
            let num = |name: &str| {
                fs::read_to_string(hw.join(name))
                    .ok()
                    .and_then(|v| v.trim().parse::<f64>().ok())
            };
            // The card's own memory, in bytes (amdgpu).
            let memory = |name: &str| {
                fs::read_to_string(device.join(name))
                    .ok()
                    .and_then(|v| v.trim().parse::<f64>().ok())
                    .map(|b| b / 1_048_576.0)
            };
            let started = std::time::Instant::now();
            while !flag.load(Ordering::Relaxed) && started.elapsed() < MAX_RECORD {
                let vram = memory("mem_info_vram_used")
                    .zip(memory("mem_info_vram_total"))
                    .map(|(u, t)| format!(", {u:.0} MiB, {t:.0} MiB"))
                    .unwrap_or_default();
                let line = format!(
                    "{}, {:.0}, {:.2} W, {:.0} MHz, {:.0} MHz{vram}\n",
                    crate::clock::now().strftime(TS),
                    num("temp1_input").unwrap_or(0.0) / 1000.0,
                    num("power1_average")
                        .or_else(|| num("power1_input"))
                        .unwrap_or(0.0)
                        / 1e6,
                    num("freq1_input").unwrap_or(0.0) / 1e6,
                    num("freq2_input").unwrap_or(0.0) / 1e6,
                );
                let _ = f.write_all(line.as_bytes());
                std::thread::sleep(std::time::Duration::from_secs(SAMPLE_SECS));
            }
        })
        .ok()?;
    Some(Recorder { stop })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub at: DateTime,
    pub temp: f64,
    pub watts: f64,
    pub clock: f64,
    /// Graphics memory in MiB: (used, all of it). Recordings from before beta.59 don't have it.
    pub memory: Option<(f64, f64)>,
}

pub fn parse(text: &str) -> Vec<Sample> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split(',').map(str::trim).collect();
            let at = crate::clock::parse(c.first()?, TS)?;
            let n = |s: &str| s.split_whitespace().next()?.parse::<f64>().ok();
            // The two cells in MiB, wherever they are (a friend's recording has fewer columns).
            let mut mib = c.iter().filter(|x| x.ends_with("MiB")).filter_map(|x| n(x));
            Some(Sample {
                memory: mib.next().zip(mib.next()),
                at,
                temp: n(c.get(1)?)?,
                watts: n(c.get(2)?)?,
                clock: n(c.get(3)?)?,
            })
        })
        .collect()
}

/// The newest GPU log for a game, if any.
pub fn latest(paths: &Paths, app_id: &str) -> Option<(PathBuf, String)> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&format!("{app_id}-")))
        })
        .collect();
    files.sort();
    let p = files.pop()?;
    let t = fs::read_to_string(&p).ok()?;
    Some((p, t))
}

/// From here on a card slows itself down or worse.
const HOT: f64 = 85.0;
/// This share of the card's memory in use counts as full.
const FULL: f64 = 0.95;

/// What the readings say about heat, power and memory.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Verdict {
    /// Nothing in the readings points at the card.
    pub fine: bool,
    /// "Heat, power and memory look fine (at most 71 °C, 136 W, 7.6 of 12.0 GB), so they
    /// probably weren't the cause."
    pub text: String,
}

fn gb(mib: f64) -> String {
    format!("{:.1}", mib / 1024.0)
}

/// The plain verdict on a recording: heat, power and memory. None with too few readings.
pub fn verdict(samples: &[Sample], crash_at: Option<DateTime>) -> Option<Verdict> {
    let s: Vec<&Sample> = samples
        .iter()
        .filter(|x| x.watts > 0.0 || x.temp > 0.0)
        .collect();
    if s.len() < 3 {
        return None;
    }
    let max_t = s.iter().map(|x| x.temp).fold(0.0, f64::max);
    let max_w = s.iter().map(|x| x.watts).fold(0.0, f64::max);
    let memory = s
        .iter()
        .filter_map(|x| x.memory)
        .filter(|(_, all)| *all > 0.0)
        .max_by(|a, b| a.0.total_cmp(&b.0));
    let mut most = format!("at most {max_t:.0} °C, {max_w:.0} W");
    if let Some((used, all)) = memory {
        most.push_str(&format!(", {} of {} GB", gb(used), gb(all)));
    }
    let mut bad: Vec<String> = Vec::new();
    if max_t >= HOT {
        bad.push(format!(
            "The card got hot ({max_t:.0} °C): check its cooling and fans."
        ));
    }
    if let Some((used, all)) = memory.filter(|(u, a)| u / a >= FULL) {
        bad.push(format!(
            "The card's memory was full ({} of {} GB): lower the texture quality, which can stop crashes and stutter.",
            gb(used),
            gb(all)
        ));
    }
    let what = if memory.is_some() {
        "Heat, power and memory"
    } else {
        "Heat and power"
    };
    Some(if bad.is_empty() {
        Verdict {
            fine: true,
            text: format!(
                "{what} look fine ({most}){}",
                if crash_at.is_some() {
                    ", so they probably weren't the cause."
                } else {
                    "."
                }
            ),
        }
    } else {
        Verdict {
            fine: false,
            text: format!("{} ({most}.)", bad.join(" ")),
        }
    })
}

/// A plain sentence or two about the card, ideally around a crash.
pub fn describe(samples: &[Sample], crash_at: Option<DateTime>) -> Option<String> {
    let mut out = verdict(samples, crash_at)?.text;
    let Some(c) = crash_at else {
        return Some(out);
    };
    let before: Vec<&Sample> = samples
        .iter()
        .filter(|x| x.watts > 0.0 || x.temp > 0.0)
        .filter(|x| x.at <= c && x.at >= c - crate::clock::secs(30))
        .collect();
    if let (Some(first), Some(last)) = (before.first(), before.last()) {
        let stalled = last.watts < first.watts * 0.6 && last.clock >= first.clock * 0.9;
        let span = |f: &dyn Fn(&&Sample) -> f64| {
            (
                before.iter().map(f).fold(f64::MAX, f64::min),
                before.iter().map(f).fold(0.0, f64::max),
            )
        };
        let (t0, t1) = span(&|x| x.temp);
        let (w0, w1) = span(&|x| x.watts);
        out.push_str(&format!(
            " In the 30 seconds before the crash: {t0:.0}–{t1:.0} °C, {w0:.0}–{w1:.0} W."
        ));
        if stalled {
            out.push_str(" Power fell while the clock stayed high: the card was waiting on stuck work, not overheating or short of power.");
        }
    }
    Some(out)
}

/// Every recording of a game: (when that start began, the readings), oldest first.
pub fn for_game(paths: &Paths, app_id: &str) -> Vec<(DateTime, PathBuf)> {
    let mut out: Vec<(DateTime, PathBuf)> = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let stamp = name
                .strip_prefix(&format!("{app_id}-"))?
                .strip_suffix(".csv")?;
            let at = crate::clock::parse(stamp, "%Y-%m-%dT%H-%M-%S")?;
            Some((at, e.path()))
        })
        .collect();
    out.sort();
    out
}

/// The recording of the start that began at `start`, if there is one.
pub fn of_start(logs: &[(DateTime, PathBuf)], start: DateTime) -> Option<&Path> {
    logs.iter()
        .find(|(at, _)| crate::clock::between(*at, start).as_secs().abs() < 90)
        .map(|(_, p)| p.as_path())
}

/// The newest MangoHud recording written after `since` ("Record performance").
pub fn latest_performance(paths: &Paths, since: Option<DateTime>) -> Option<(PathBuf, String)> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> =
        fs::read_dir(paths.state.join("performance"))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "csv"))
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
    files.sort();
    let (t, p) = files.pop()?;
    let written = crate::clock::from_system(t)?;
    if since.is_some_and(|s| written < s) {
        return None;
    }
    Some((p.clone(), fs::read_to_string(&p).ok()?))
}

/// "Average 142 FPS, 1% low 61 FPS, 23 hitches over 50 ms (worst 410 ms)."
pub fn performance_summary(mangohud_csv: &str) -> Option<String> {
    let mut lines = mangohud_csv.lines();
    let header = lines.by_ref().find(|l| l.starts_with("fps,"))?;
    let cols: Vec<&str> = header.split(',').collect();
    let fi = cols.iter().position(|c| *c == "fps")?;
    let ti = cols.iter().position(|c| *c == "frametime")?;
    let mut fps = Vec::new();
    let mut ft = Vec::new();
    for l in lines {
        let v: Vec<&str> = l.split(',').collect();
        if let (Some(f), Some(t)) = (
            v.get(fi).and_then(|x| x.parse::<f64>().ok()),
            v.get(ti).and_then(|x| x.parse::<f64>().ok()),
        ) {
            fps.push(f);
            ft.push(t);
        }
    }
    if ft.len() < 10 {
        return None;
    }
    let avg = fps.iter().sum::<f64>() / fps.len() as f64;
    let mut sorted = ft.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p99 = sorted[(sorted.len() * 99 / 100).min(sorted.len() - 1)];
    let hitches = ft.iter().filter(|t| **t > 50.0).count();
    let worst = sorted.last().copied().unwrap_or(0.0);
    Some(format!(
        "Average {avg:.0} FPS, 1% low {:.0} FPS, {hitches} hitch{} over 50 ms (worst {worst:.0} ms).",
        1000.0 / p99.max(0.1),
        if hitches == 1 { "" } else { "es" }
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn sums_up_a_mangohud_recording() {
        let mut csv = String::from("os,cpu,gpu\nLinux,9950X3D,RTX 5090\nfps,frametime,cpu_load\n");
        for _ in 0..98 {
            csv.push_str("144,6.9,20\n");
        }
        csv.push_str("10,100,20\n12,80,20\n");
        let s = performance_summary(&csv).unwrap();
        assert!(s.starts_with("Average 141 FPS"), "{s}");
        assert!(s.contains("2 hitches over 50 ms (worst 100 ms)"), "{s}");
    }

    use super::*;

    const MATT: &str = "timestamp, temperature.gpu, power.draw [W], clocks.current.graphics [MHz], clocks.current.memory [MHz], pstate
2026/11/25 17:29:13.525, 57.84, 234.65 W, 2910 MHz, 14001 MHz, P0
2026/11/25 17:29:15.525, 57.78, 235.61 W, 2910 MHz, 14001 MHz, P0
2026/11/25 17:29:17.525, 58.45, 246.91 W, 2902 MHz, 14001 MHz, P0
2026/11/25 17:29:19.526, 52.27, 100.15 W, 2550 MHz, 14001 MHz, P0
2026/11/25 17:29:21.526, 57.49, 208.82 W, 2902 MHz, 14001 MHz, P0
2026/11/25 17:29:25.526, 53.93, 172.99 W, 2940 MHz, 14001 MHz, P0
2026/11/25 17:29:27.526, 53.38, 117.43 W, 2940 MHz, 14001 MHz, P0
2026/11/25 17:29:29.527, 52.32, 113.23 W, 2940 MHz, 14001 MHz, P0
";

    #[test]
    fn reads_the_log_from_halo_and_explains_it() {
        let s = parse(MATT);
        assert_eq!(s.len(), 8);
        let crash = crate::clock::parse("2026-11-25 17:29:29", "%Y-%m-%d %H:%M:%S").unwrap();
        let d = describe(&s, Some(crash)).unwrap();
        assert!(
            d.contains("Heat and power look fine (at most 58 °C, 247 W)"),
            "{d}"
        );
        assert!(d.contains("waiting on stuck work"), "{d}");
    }

    #[test]
    fn says_whether_heat_power_or_memory_could_be_the_cause() {
        // The columns a player gets from the nvidia-smi command CachyPlay gives a friend.
        let log = |temp: f64, used: u32| {
            (0..5)
                .map(|i| {
                    format!("2026/12/27 10:18:{:02}.562, {temp}, 134.96 W, 1912 MHz, {used} MiB, 12288 MiB\n", 10 + i)
                })
                .collect::<String>()
        };
        let at = crate::clock::parse("2026-12-27 10:18:15", "%Y-%m-%d %H:%M:%S");
        let v = verdict(&parse(&log(70.6, 7737)), at).unwrap();
        assert!(v.fine);
        assert_eq!(
            v.text,
            "Heat, power and memory look fine (at most 71 °C, 135 W, 7.6 of 12.0 GB), so they probably weren't the cause."
        );
        // No crash: nothing to blame, so no "weren't the cause".
        assert!(verdict(&parse(&log(70.6, 7737)), None)
            .unwrap()
            .text
            .ends_with("GB)."));
        let v = verdict(&parse(&log(70.0, 12100)), at).unwrap();
        assert!(
            !v.fine && v.text.contains("memory was full (11.8 of 12.0 GB)"),
            "{}",
            v.text
        );
        let v = verdict(&parse(&log(91.0, 4000)), at).unwrap();
        assert!(!v.fine && v.text.contains("got hot (91 °C)"), "{}", v.text);
        assert!(verdict(&[], at).is_none());
    }

    #[test]
    fn keeps_the_newest_logs_only() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        fs::create_dir_all(dir(&p)).unwrap();
        for i in 0..25 {
            fs::write(dir(&p).join(format!("1-{i:03}.csv")), "x").unwrap();
        }
        prune(&p);
        assert_eq!(fs::read_dir(dir(&p)).unwrap().count(), KEEP);
        assert!(latest(&p, "1").unwrap().0.ends_with("1-024.csv"));
    }

    #[test]
    fn a_new_recording_outlives_older_ones_of_other_games() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        fs::create_dir_all(dir(&p)).unwrap();
        let file =
            |app: &str, day: u32| dir(&p).join(format!("{app}-2026-12-{day:02}T10-00-00.csv"));
        for d in 1..=20 {
            fs::write(file("292030", d), "x").unwrap();
        }
        // Halo's number sorts first, but it's the newest.
        fs::write(file("1240440", 27), "x").unwrap();
        prune(&p);
        assert!(file("1240440", 27).exists());
        assert!(!file("292030", 1).exists() && file("292030", 2).exists());
    }
}
