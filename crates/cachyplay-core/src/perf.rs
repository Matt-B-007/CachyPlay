// SPDX-License-Identifier: GPL-3.0-or-later
//! Lag spikes: recording a start's frame times with MangoHud (nothing shown on screen), finding
//! the frames that took much longer than the game's usual frame, and what they have in common.
//!
//! A spike is measured against the game's own usual frame time, not a fixed number: at 144 FPS a
//! 30 ms frame is a visible hitch, at 30 FPS it's normal. Each spike gets a cause when the
//! recording shows one: shaders being built (right after the start or a loading moment), the GPU
//! slowing down (its clock drops at the spike: heat or power), memory running out (swap grows),
//! or something on a timer (spikes evenly spaced).

use crate::clock::DateTime;
use crate::crashmatch::Session;
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// A frame this long is a freeze people notice, not a small hitch.
pub const FREEZE_MS: f32 = 100.0;
/// Frames this long are a loading screen or the game paused (alt-tab), not stutter.
const LOADING_MS: f32 = 1500.0;
/// Shader hitches: within this long of the start or of a loading moment.
const SHADER_WINDOW: f64 = 180.0;
/// Points in the frame-time chart.
const CHART_POINTS: usize = 300;
/// Bumped when the analysis changes, so cached results are redone.
const ANALYSIS_VERSION: u32 = 2;

/// MangoHud settings: log every frame, with the GPU, CPU and memory, and show nothing.
pub const MANGOHUD_CONFIG: &str = "no_display,autostart_log=1,log_duration=0,log_interval=0,\
fps,frametime,gpu_stats,gpu_temp,gpu_core_clock,gpu_power,vram,cpu_stats,cpu_temp,ram,swap";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    /// The GPU's clock dropped at the spike: heat (hot) or a power limit.
    Heat,
    Memory,
    Shaders,
    Timer,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Spike {
    /// Seconds from the start of the recording.
    pub at: f64,
    pub ms: f32,
    pub cause: Cause,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub cause: Cause,
    pub count: usize,
    /// "likely" when the recording shows it clearly, "possible" when it only fits.
    pub confidence: String,
    /// What the recording shows, in a sentence.
    pub evidence: String,
    /// How much it hurt the slowest moments: the share of all spike time.
    pub weight: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Recording {
    #[serde(default)]
    pub version: u32,
    pub secs: f64,
    pub avg_fps: f32,
    /// FPS at the slowest 1% of frames.
    pub low_fps: f32,
    pub usual_ms: f32,
    pub threshold_ms: f32,
    pub freezes: usize,
    pub hitches: usize,
    pub worst_ms: f32,
    pub worst_at: f64,
    /// Loading screens and pauses left out.
    pub loading: usize,
    pub spikes: Vec<Spike>,
    pub findings: Vec<Finding>,
    /// The longest frame in each of [`CHART_POINTS`] slices of the recording.
    pub chart: Vec<f32>,
    /// The GPU clock (MHz) in each slice, when MangoHud logged it.
    #[serde(default)]
    pub clock: Vec<f32>,
    #[serde(default)]
    pub clock_usual: Option<f32>,
    #[serde(default)]
    pub temp_peak: Option<f32>,
}

#[derive(Default, Clone)]
struct Frame {
    t: f64,
    ms: f32,
    clock: Option<f32>,
    temp: Option<f32>,
    swap: Option<f32>,
    vram: Option<f32>,
}

fn parse(csv: &str) -> Vec<Frame> {
    let mut lines = csv.lines();
    let Some(header) = lines.by_ref().find(|l| l.starts_with("fps,")) else {
        return Vec::new();
    };
    let cols: Vec<&str> = header.split(',').map(str::trim).collect();
    let col = |n: &str| cols.iter().position(|c| *c == n);
    let (Some(ft), elapsed) = (col("frametime"), col("elapsed")) else {
        return Vec::new();
    };
    let (clock, temp, swap, vram) = (
        col("gpu_core_clock"),
        col("gpu_temp"),
        col("swap_used"),
        col("gpu_vram_used"),
    );
    let mut out = Vec::new();
    let mut t = 0.0f64;
    let mut first_elapsed: Option<f64> = None;
    for l in lines {
        let v: Vec<&str> = l.split(',').collect();
        let num = |i: Option<usize>| {
            i.and_then(|i| v.get(i))
                .and_then(|x| x.trim().parse::<f64>().ok())
        };
        let Some(ms) = num(Some(ft)) else { continue };
        // MangoHud's "elapsed" is nanoseconds since logging began; without it, add up frames.
        t = match num(elapsed) {
            Some(ns) => {
                let base = *first_elapsed.get_or_insert(ns);
                (ns - base) / 1e9
            }
            None => t + ms / 1000.0,
        };
        let pos = |x: Option<f64>| x.filter(|x| *x > 0.0).map(|x| x as f32);
        out.push(Frame {
            t,
            ms: ms as f32,
            clock: pos(num(clock)),
            temp: pos(num(temp)),
            swap: num(swap).map(|x| x as f32),
            vram: pos(num(vram)),
        });
    }
    out
}

fn median(mut v: Vec<f32>) -> Option<f32> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    Some(v[v.len() / 2])
}

/// Analyse one MangoHud recording.
pub fn analyze(csv: &str) -> Option<Recording> {
    let all = parse(csv);
    if all.len() < 120 {
        return None;
    }
    let loading_at: Vec<f64> = all
        .iter()
        .filter(|f| f.ms >= LOADING_MS)
        .map(|f| f.t)
        .collect();
    let frames: Vec<&Frame> = all.iter().filter(|f| f.ms < LOADING_MS).collect();
    let secs = all.last().map_or(0.0, |f| f.t);
    let usual = median(frames.iter().map(|f| f.ms).collect())?;
    let threshold = (usual * 2.5).max(usual + 6.0);
    let total_ms: f64 = frames.iter().map(|f| f.ms as f64).sum();
    let avg_fps = (frames.len() as f64 / (total_ms / 1000.0)).max(0.0) as f32;
    let mut sorted: Vec<f32> = frames.iter().map(|f| f.ms).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p99 = sorted[(sorted.len() * 99 / 100).min(sorted.len() - 1)];
    let clock_usual = median(frames.iter().filter_map(|f| f.clock).collect());
    let temp_peak = frames.iter().filter_map(|f| f.temp).reduce(f32::max);
    let vram_peak = frames.iter().filter_map(|f| f.vram).reduce(f32::max);

    // Spikes: frames over the threshold, frames within half a second joined into one.
    let mut spikes: Vec<(usize, f32)> = Vec::new();
    for (i, f) in frames.iter().enumerate() {
        if f.ms < threshold {
            continue;
        }
        match spikes.last_mut() {
            Some((j, ms)) if f.t - frames[*j].t < 0.5 => {
                if f.ms > *ms {
                    *j = i;
                    *ms = f.ms;
                }
            }
            _ => spikes.push((i, f.ms)),
        }
    }
    let near = |i: usize, secs: f64| {
        let t = frames[i].t;
        frames.iter().filter(move |f| (f.t - t).abs() <= secs)
    };
    let mut out: Vec<Spike> = spikes
        .iter()
        .map(|&(i, ms)| {
            let f = frames[i];
            let clock_drop = match (
                clock_usual,
                near(i, 1.0).filter_map(|x| x.clock).reduce(f32::min),
            ) {
                (Some(u), Some(low)) => low < u * 0.85,
                _ => false,
            };
            let swap_grew = {
                let s: Vec<f32> = near(i, 2.0).filter_map(|x| x.swap).collect();
                match (s.first(), s.last()) {
                    (Some(a), Some(b)) => b - a > 0.05,
                    _ => false,
                }
            };
            let vram_full = match (vram_peak, f.vram) {
                (Some(p), Some(v)) => {
                    v >= p * 0.98
                        && p > 0.0
                        && near(i, 2.0).any(|x| x.vram.is_some_and(|y| y < v * 0.97))
                }
                _ => false,
            };
            let after_load =
                f.t < SHADER_WINDOW || loading_at.iter().any(|l| f.t > *l && f.t - l < 60.0);
            let cause = if clock_drop {
                Cause::Heat
            } else if swap_grew || vram_full {
                Cause::Memory
            } else if after_load {
                Cause::Shaders
            } else {
                Cause::Unknown
            };
            Spike { at: f.t, ms, cause }
        })
        .collect();

    // Evenly spaced leftovers: something running on a timer.
    let left: Vec<f64> = out
        .iter()
        .filter(|s| s.cause == Cause::Unknown)
        .map(|s| s.at)
        .collect();
    if left.len() >= 4 {
        let gaps: Vec<f64> = left.windows(2).map(|w| w[1] - w[0]).collect();
        let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
        let sd = (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gaps.len() as f64).sqrt();
        if mean > 2.0 && sd / mean < 0.15 {
            for s in out.iter_mut().filter(|s| s.cause == Cause::Unknown) {
                s.cause = Cause::Timer;
            }
        }
    }

    let worst = out
        .iter()
        .cloned()
        .max_by(|a, b| a.ms.partial_cmp(&b.ms).unwrap_or(std::cmp::Ordering::Equal));
    let freezes = out.iter().filter(|s| s.ms >= FREEZE_MS).count();
    let chart = slices(&frames, secs, |fs| {
        fs.iter().map(|f| f.ms).reduce(f32::max).unwrap_or(0.0)
    });
    let clock = if clock_usual.is_some() {
        slices(&frames, secs, |fs| {
            median(fs.iter().filter_map(|f| f.clock).collect()).unwrap_or(0.0)
        })
    } else {
        Vec::new()
    };
    let mut rec = Recording {
        version: ANALYSIS_VERSION,
        secs,
        avg_fps,
        low_fps: 1000.0 / p99.max(0.1),
        usual_ms: usual,
        threshold_ms: threshold,
        freezes,
        hitches: out.len() - freezes,
        worst_ms: worst.as_ref().map_or(0.0, |w| w.ms),
        worst_at: worst.as_ref().map_or(0.0, |w| w.at),
        loading: loading_at.len(),
        spikes: out,
        findings: Vec::new(),
        chart,
        clock,
        clock_usual,
        temp_peak,
    };
    rec.findings = findings(&rec, &frames);
    Some(rec)
}

fn slices(frames: &[&Frame], secs: f64, f: impl Fn(&[&Frame]) -> f32) -> Vec<f32> {
    let mut buckets: Vec<Vec<&Frame>> = vec![Vec::new(); CHART_POINTS];
    for fr in frames {
        let i = ((fr.t / secs.max(1.0)) * CHART_POINTS as f64) as usize;
        buckets[i.min(CHART_POINTS - 1)].push(fr);
    }
    buckets.iter().map(|b| f(b)).collect()
}

fn minute(t: f64) -> i64 {
    (t / 60.0).floor() as i64
}

fn findings(r: &Recording, frames: &[&Frame]) -> Vec<Finding> {
    let total: f32 = r
        .spikes
        .iter()
        .map(|s| s.ms - r.usual_ms)
        .sum::<f32>()
        .max(1.0);
    let causes: BTreeSet<Cause> = r.spikes.iter().map(|s| s.cause).collect();
    let mut out: Vec<Finding> = causes
        .into_iter()
        .map(|c| {
            let these: Vec<&Spike> = r.spikes.iter().filter(|s| s.cause == c).collect();
            let n = these.len();
            let (first, last) = (these[0].at, these[n - 1].at);
            let span = if minute(first) == minute(last) {
                format!("around minute {}", minute(first))
            } else {
                format!("minutes {} to {}", minute(first), minute(last))
            };
            let (confidence, evidence) = match c {
                Cause::Heat => {
                    let low = these
                        .iter()
                        .filter_map(|s| frames.iter().filter(|f| (f.t - s.at).abs() <= 1.0).filter_map(|f| f.clock).reduce(f32::min))
                        .reduce(f32::min);
                    let hot = r.temp_peak.is_some_and(|t| t >= 80.0);
                    let why = if hot { "as it got hot" } else { "without getting hot, so likely a power limit" };
                    (
                        if n >= 3 { "likely" } else { "possible" },
                        format!(
                            "In {span}, the GPU clock dropped at every one of these, {why}: from {} to {} MHz{}.",
                            thousands(r.clock_usual.unwrap_or(0.0)),
                            thousands(low.unwrap_or(0.0)),
                            r.temp_peak.filter(|_| hot).map(|t| format!(" at {t:.0} °C")).unwrap_or_default()
                        ),
                    )
                }
                Cause::Shaders => {
                    // Clusters more than two minutes apart: "at the start and around minute 22".
                    let mut groups: Vec<f64> = Vec::new();
                    let mut prev: Option<f64> = None;
                    for s in &these {
                        if prev.is_none_or(|p| s.at - p > 120.0) {
                            groups.push(s.at);
                        }
                        prev = Some(s.at);
                    }
                    let places: Vec<String> = groups
                        .iter()
                        .map(|g| if *g < 120.0 { "at the start".to_string() } else { format!("around minute {}", minute(*g)) })
                        .collect();
                    let places = match places.as_slice() {
                        [one] => one.clone(),
                        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
                        [] => span.clone(),
                    };
                    (
                        if n >= 5 { "likely" } else { "possible" },
                        format!("All within 3 minutes of the game starting or a new area loading: {places}."),
                    )
                }
                Cause::Memory => (
                    "likely",
                    format!("In {span}, swap or graphics memory filled up right as these happened."),
                ),
                Cause::Timer => (
                    "possible",
                    format!("Evenly spaced, about every {:.0} s: something in the background on a timer.", (last - first) / (n.max(2) - 1) as f64),
                ),
                Cause::Unknown => (
                    "",
                    "Memory, swap and the GPU clock were normal at those moments.".to_string(),
                ),
            };
            let weight = these.iter().map(|s| s.ms - r.usual_ms).sum::<f32>() / total;
            Finding { cause: c, count: n, confidence: confidence.into(), evidence, weight }
        })
        .collect();
    // Unknown last; otherwise biggest effect on the slowest moments first.
    out.sort_by(|a, b| {
        (a.cause == Cause::Unknown)
            .cmp(&(b.cause == Cause::Unknown))
            .then(
                b.weight
                    .partial_cmp(&a.weight)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    out
}

fn thousands(x: f32) -> String {
    let n = x.round() as i64;
    if n >= 1000 {
        format!("{},{:03}", n / 1000, n % 1000)
    } else {
        n.to_string()
    }
}

impl Recording {
    pub fn smooth(&self) -> bool {
        self.freezes == 0 && (self.hitches as f64) <= (self.secs / 600.0).max(1.0)
    }

    pub fn count(&self, c: Cause) -> usize {
        self.spikes.iter().filter(|s| s.cause == c).count()
    }

    /// One sentence that answers "how did it run?".
    pub fn verdict(&self) -> String {
        if self.smooth() {
            return match self.count(Cause::Shaders) {
                0 => "Smooth.".into(),
                _ => "Smooth. Shader hitches are fading.".into(),
            };
        }
        let name = |f: &Finding| match f.cause {
            Cause::Shaders => "shaders being built early on".to_string(),
            Cause::Heat => {
                let m = self
                    .spikes
                    .iter()
                    .find(|s| s.cause == Cause::Heat)
                    .map_or(0, |s| minute(s.at));
                format!("the GPU slowing down from heat around minute {m}")
            }
            Cause::Memory => "memory running out".to_string(),
            Cause::Timer => "something in the background on a timer".to_string(),
            Cause::Unknown => "hitches with no clear cause".to_string(),
        };
        let known: Vec<&Finding> = self
            .findings
            .iter()
            .filter(|f| f.cause != Cause::Unknown)
            .collect();
        match known.as_slice() {
            [] => "Some hitches, with no clear cause.".into(),
            [one] => format!("Mostly {}.", name(one)),
            [a, b, ..] => format!("Mostly {}, plus {}.", name(a), name(b)),
        }
    }

    /// "4 noticeable freezes and 27 small hitches: about one every 2 minutes, most of them in the first 3."
    pub fn numbers(&self) -> String {
        let n = self.spikes.len();
        if n == 0 {
            return "No hitches at all.".into();
        }
        let every = self.secs / n as f64 / 60.0;
        let often = if every < 1.0 {
            "more than one a minute".to_string()
        } else {
            format!(
                "about one every {:.0} minute{}",
                every,
                if every.round() as i64 == 1 { "" } else { "s" }
            )
        };
        let early = self.spikes.iter().filter(|s| s.at < SHADER_WINDOW).count();
        let most_early = if early * 2 > n {
            ", most of them in the first 3"
        } else {
            ""
        };
        let plural = |k: usize, one: &str, many: &str| {
            if k == 1 {
                format!("1 {one}")
            } else {
                format!("{k} {many}")
            }
        };
        format!(
            "{} and {}: {often}{most_early}.",
            plural(self.freezes, "noticeable freeze", "noticeable freezes"),
            plural(self.hitches, "small hitch", "small hitches"),
        )
    }
}

/* ---------- which games record, and the recordings found for a game ---------- */

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Choices {
    /// Record every start of these games.
    #[serde(default)]
    pub every_start: BTreeSet<String>,
    /// Record the next start of these games, then stop.
    #[serde(default)]
    pub next_start: BTreeSet<String>,
}

pub fn dir(paths: &Paths) -> PathBuf {
    paths.state.join("performance")
}

fn choices_file(paths: &Paths) -> PathBuf {
    dir(paths).join("choices.json")
}

pub fn choices(paths: &Paths) -> Choices {
    crate::manage::read_json(&choices_file(paths)).unwrap_or_default()
}

/// "off", "next" or "every".
pub fn mode(paths: &Paths, app_id: &str) -> &'static str {
    let c = choices(paths);
    if c.every_start.contains(app_id) {
        "every"
    } else if c.next_start.contains(app_id) {
        "next"
    } else {
        "off"
    }
}

pub fn set_mode(paths: &Paths, app_id: &str, mode: &str) -> anyhow::Result<()> {
    let mut c = choices(paths);
    c.every_start.remove(app_id);
    c.next_start.remove(app_id);
    match mode {
        "every" => {
            c.every_start.insert(app_id.to_string());
        }
        "next" => {
            c.next_start.insert(app_id.to_string());
        }
        "off" => {}
        other => anyhow::bail!("unknown recording choice {other:?}"),
    }
    std::fs::create_dir_all(dir(paths))?;
    crate::manage::write_json(&choices_file(paths), &c)
}

/// Whether this start should be recorded. A "next start" choice is used up by asking.
pub fn record_this_start(paths: &Paths, app_id: &str) -> bool {
    let mut c = choices(paths);
    if c.every_start.contains(app_id) {
        return true;
    }
    if c.next_start.remove(app_id) {
        let _ = crate::manage::write_json(&choices_file(paths), &c);
        return true;
    }
    false
}

/// A recording matched to one of the game's starts.
#[derive(Debug, Clone, Serialize)]
pub struct Recorded {
    #[serde(skip)]
    pub start: DateTime,
    /// The start's key, as in the run notes ("2026-11-28T20:12:00").
    pub start_key: String,
    /// "Today, 7:40 PM".
    pub when: String,
    pub played_secs: i64,
    pub file: PathBuf,
    /// "Mostly shaders being built early on, plus …".
    pub verdict: String,
    /// "4 noticeable freezes and 27 small hitches: …".
    pub numbers: String,
    pub recording: Recording,
}

/// The game's recordings, oldest first, each matched to the start it was written during. CachyPlay
/// writes them to a folder for the game; older ones in the shared folder must also have begun
/// within a few minutes of the game's start (MangoHud puts the time it began in the file name).
/// Each file is analysed once; the result is kept next to it.
pub fn for_game(paths: &Paths, sessions: &[&Session]) -> Vec<Recorded> {
    let Some(app_id) = sessions.first().map(|s| s.app_id.clone()) else {
        return Vec::new();
    };
    let files = |d: PathBuf, own: bool| {
        std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(move |e| (e, own))
    };
    let mut out = Vec::new();
    for (e, own) in files(dir(paths).join(&app_id), true).chain(files(dir(paths), false)) {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "csv") {
            continue;
        }
        let Some(written) = e
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(crate::clock::from_system)
        else {
            continue;
        };
        let began = began_at(&p);
        let Some(s) = sessions.iter().find(|s| {
            let during = written >= s.start
                && s.end
                    .is_none_or(|end| written <= end + crate::clock::secs(120));
            let from_start = began.is_some_and(|b| {
                b >= s.start - crate::clock::secs(60) && b <= s.start + crate::clock::secs(300)
            });
            during && (own || from_start)
        }) else {
            continue;
        };
        let Some(recording) = cached(&p) else {
            continue;
        };
        out.push(Recorded {
            start: s.start,
            start_key: crate::notes::key(s.start),
            when: crate::clock::short(s.start),
            played_secs: s.duration().map_or(0, |d| d.as_secs()),
            file: p,
            verdict: recording.verdict(),
            numbers: recording.numbers(),
            recording,
        });
    }
    out.sort_by_key(|r| r.start);
    out
}

/// When MangoHud began writing: the end of its file name, "Game_2026-11-28_20-12-00.csv".
fn began_at(csv: &Path) -> Option<DateTime> {
    let stem = csv.file_stem()?.to_str()?;
    let tail = stem.get(stem.len().checked_sub(19)?..)?;
    crate::clock::parse(tail, "%Y-%m-%d_%H-%M-%S")
}

/// A recording's summary kept next to it, while it still matches the file.
#[derive(Serialize, Deserialize)]
struct Kept {
    len: u64,
    recording: Recording,
}

fn summary_file(csv: &Path) -> PathBuf {
    csv.with_extension("summary.json")
}

/// The recording's summary: the one kept next to it, else worked out and remembered in memory.
/// Reads only, so opening a game's page writes nothing ([`keep_summaries`] saves them).
fn cached(csv: &Path) -> Option<Recording> {
    type Seen = HashMap<(PathBuf, u64), Recording>;
    static SEEN: std::sync::Mutex<Option<Seen>> = std::sync::Mutex::new(None);
    let (_, len, _) = crate::fsutil::stamp(csv)?;
    if let Some(k) = crate::manage::read_json::<Kept>(&summary_file(csv)) {
        if k.len == len && k.recording.version == ANALYSIS_VERSION {
            return Some(k.recording);
        }
    }
    let key = (csv.to_path_buf(), len);
    let seen = || SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(r) = seen().get_or_insert_with(HashMap::new).get(&key) {
        return Some(r.clone());
    }
    let recording = analyze(&std::fs::read_to_string(csv).ok()?)?;
    seen()
        .get_or_insert_with(HashMap::new)
        .insert(key, recording.clone());
    Some(recording)
}

/// Save a summary next to each of the game's recordings that lacks an up-to-date one, so later
/// reads skip the long file. Done after a start (see advice::settle), not when a page is read.
pub fn keep_summaries(paths: &Paths, app_id: &str) {
    let csvs = [dir(paths).join(app_id), dir(paths)]
        .into_iter()
        .flat_map(|d| std::fs::read_dir(d).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "csv"));
    for csv in csvs {
        let Some((_, len, _)) = crate::fsutil::stamp(&csv) else {
            continue;
        };
        let kept = crate::manage::read_json::<Kept>(&summary_file(&csv));
        if kept.is_some_and(|k| k.len == len && k.recording.version == ANALYSIS_VERSION) {
            continue;
        }
        if let Some(recording) = cached(&csv) {
            let _ = crate::manage::write_json(&summary_file(&csv), &Kept { len, recording });
        }
    }
}

/* ---------- the frame-rate cap for heat ---------- */

/// A frame-rate cap a little under what the game averages: common screen rates minus a few.
pub fn cap_for(avg_fps: f32) -> Option<u32> {
    [237u32, 162, 141, 116, 90, 72, 58]
        .into_iter()
        .find(|c| (*c as f32) <= avg_fps)
}

/// The cap as a fix: DXVK and VKD3D-Proton's own frame limiters (Direct3D 9–12 games under Proton).
pub fn cap_env(fps: u32) -> Vec<(String, String)> {
    vec![
        ("DXVK_FRAME_RATE".into(), fps.to_string()),
        ("VKD3D_FRAME_RATE".into(), fps.to_string()),
    ]
}

/// Before and after a fix: the last recording before it went on and the first after.
#[derive(Debug, Clone, Serialize)]
pub struct Compare {
    pub fix: String,
    pub cause: Option<Cause>,
    pub before_count: usize,
    pub after_count: usize,
    pub before_low: f32,
    pub after_low: f32,
    pub before_temp: Option<f32>,
    pub after_temp: Option<f32>,
    pub helped: bool,
}

pub fn compare(
    recs: &[Recorded],
    fix: &str,
    at: DateTime,
    cause: Option<Cause>,
) -> Option<Compare> {
    let before = recs.iter().rev().find(|r| r.start < at)?;
    let after = recs.iter().find(|r| r.start > at)?;
    let count = |r: &Recording| cause.map_or(r.spikes.len(), |c| r.count(c));
    let (b, a) = (count(&before.recording), count(&after.recording));
    Some(Compare {
        fix: fix.to_string(),
        cause,
        before_count: b,
        after_count: a,
        before_low: before.recording.low_fps,
        after_low: after.recording.low_fps,
        before_temp: before.recording.temp_peak,
        after_temp: after.recording.temp_peak,
        helped: a < b && after.recording.low_fps >= before.recording.low_fps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up hour at about 118 FPS: shader hitches in the first 3 minutes, heat hitches at
    /// minutes 41–44 while the clock drops, a loading screen at minute 22.
    fn hour() -> String {
        let mut csv = String::from(
            "os,cpu,gpu\nLinux,cpu,gpu\nfps,frametime,gpu_temp,gpu_core_clock,swap_used,elapsed\n",
        );
        let mut t = 0.0f64;
        let mut i = 0u64;
        while t < 3600.0 {
            let m = t / 60.0;
            let mut ms = 8.5 + ((i % 7) as f64 - 3.0) * 0.2;
            let hot = (41.0..44.0).contains(&m);
            let clock = if hot && (i % 900) < 120 {
                1850.0
            } else {
                2610.0
            };
            if i.is_multiple_of(2000) && t < 170.0 {
                ms = 40.0;
            }
            if hot && i % 900 == 60 {
                ms = 35.0;
            }
            if (i as f64 - 22.0 * 60.0 * 118.0).abs() < 0.5 {
                ms = 2500.0;
            }
            let temp = if hot { 83.0 } else { 70.0 };
            csv.push_str(&format!(
                "{:.0},{ms:.2},{temp},{clock},0.5,{}\n",
                1000.0 / ms,
                (t * 1e9) as u64
            ));
            t += ms / 1000.0;
            i += 1;
        }
        csv
    }

    #[test]
    fn spikes_are_found_and_explained() {
        let r = analyze(&hour()).unwrap();
        assert!((r.usual_ms - 8.5).abs() < 0.5, "{}", r.usual_ms);
        assert_eq!(r.loading, 1, "the loading screen is left out");
        assert!(r.count(Cause::Shaders) >= 5, "{:?}", r.findings);
        assert!(r.count(Cause::Heat) >= 3, "{:?}", r.findings);
        assert_eq!(r.count(Cause::Unknown), 0);
        let shaders = r
            .findings
            .iter()
            .find(|f| f.cause == Cause::Shaders)
            .unwrap();
        assert!(
            shaders.evidence.ends_with("at the start."),
            "{}",
            shaders.evidence
        );
        let heat = r.findings.iter().find(|f| f.cause == Cause::Heat).unwrap();
        assert!(
            heat.evidence.contains("2,610 to 1,850 MHz at 83 °C"),
            "{}",
            heat.evidence
        );
        assert!(r.verdict().starts_with("Mostly "), "{}", r.verdict());
        assert!(!r.smooth());
        assert_eq!(r.chart.len(), CHART_POINTS);
    }

    #[test]
    fn a_steady_recording_is_smooth() {
        let mut csv = String::from("fps,frametime\n");
        for i in 0..20_000 {
            csv.push_str(&format!("120,{:.2}\n", 8.3 + (i % 3) as f64 * 0.1));
        }
        let r = analyze(&csv).unwrap();
        assert!(r.smooth() && r.spikes.is_empty());
        assert_eq!(r.verdict(), "Smooth.");
        assert_eq!(r.numbers(), "No hitches at all.");
    }

    #[test]
    fn evenly_spaced_hitches_point_at_a_timer() {
        let mut csv = String::from("fps,frametime\n");
        for i in 0..200_000u64 {
            let ms = if i > 30_000 && i % 3600 == 0 {
                30.0
            } else {
                8.3
            };
            csv.push_str(&format!("120,{ms}\n"));
        }
        let r = analyze(&csv).unwrap();
        assert!(r.count(Cause::Timer) >= 4, "{:?}", r.findings);
    }

    #[test]
    fn recordings_belong_to_the_game_that_made_them() {
        let base = std::env::temp_dir().join(format!("cp-perf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let paths = Paths::isolated(&base);
        let at = |x: &str| crate::clock::parse(x, "%Y-%m-%d %H:%M:%S").unwrap();
        let session = |app: &str, start: &str, end: &str| Session {
            app_id: app.into(),
            start: at(start),
            end: Some(at(end)),
            source: "Steam",
            through: String::new(),
            tool: None,
            settings: vec![],
            args: vec![],
        };
        // Halo 20:12-21:16 and Deep Rock 20:30-21:50 overlap. Only the file's folder decides.
        let halo = session("1", "2026-11-28 20:12:00", "2026-11-28 21:16:00");
        let drg = session("2", "2026-11-28 20:30:00", "2026-11-28 21:50:00");
        let mut csv = String::from("fps,frametime\n");
        for _ in 0..500 {
            csv.push_str("120,8.3\n");
        }
        let f = dir(&paths)
            .join("1")
            .join("HaloInfinite_2026-11-28_20-12-05.csv");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, &csv).unwrap();
        let set = |f: &Path, end: &str| {
            let secs = at(end)
                .to_zoned_datetime(jiff::tz::TimeZone::system())
                .unwrap()
                .timestamp()
                .as_second();
            let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64);
            std::fs::File::options()
                .write(true)
                .open(f)
                .unwrap()
                .set_modified(t)
                .unwrap();
        };
        set(&f, "2026-11-28 21:15:00");
        assert_eq!(for_game(&paths, &[&halo]).len(), 1);
        assert!(for_game(&paths, &[&drg]).is_empty());
        // An older file in the shared folder: only the game it began with gets it.
        let old = dir(&paths).join("HaloInfinite_2026-11-28_20-12-30.csv");
        std::fs::write(&old, &csv).unwrap();
        set(&old, "2026-11-28 21:15:00");
        assert_eq!(for_game(&paths, &[&halo]).len(), 2);
        assert!(for_game(&paths, &[&drg]).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn caps_sit_under_the_average() {
        assert_eq!(cap_for(118.0), Some(116));
        assert_eq!(cap_for(150.0), Some(141));
        assert_eq!(cap_for(40.0), None);
    }
}
