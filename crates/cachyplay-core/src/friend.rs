// SPDX-License-Identifier: GPL-3.0-or-later
//! Help a friend: they run one command (no CachyPlay needed) and send what it prints, or their
//! CachyPlay bug report. This reads it, says what it means and what's missing, picks the next
//! single thing to try, and writes the reply.
//!
//! What a friend sends is only ever read as text, never run. Only what was understood is kept
//! (card, driver, errors, readings), without names, addresses or IDs, in a file per friend under
//! `friends/`. None of it touches your own games, history or suggestions.

use crate::clock::DateTime;
use crate::gpulog::{self, Verdict};
use crate::manage::{read_json, write_json, Ctx};
use crate::paths::Paths;
use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The most text read from a paste or one file of a report.
const MAX_TEXT: usize = 2_000_000;
const MAX_TESTS: usize = 60;
const KEY: &str = "%Y-%m-%dT%H:%M:%S";

/// A graphics driver error in what they sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DriverError {
    /// As written in their log: "Dec 27 09:37:19".
    pub when: String,
    /// The NVIDIA Xid number; None for an AMD error.
    #[serde(default)]
    pub xid: Option<u32>,
    #[serde(default)]
    pub text: String,
}

/// What was understood from what a friend sent.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    #[serde(default)]
    pub card: String,
    #[serde(default)]
    pub driver: String,
    #[serde(default)]
    pub kernel: String,
    /// "X11" or "Wayland".
    #[serde(default)]
    pub screen: String,
    #[serde(default)]
    pub errors: Vec<DriverError>,
    /// The kernel's log was in there, so no errors means none were logged.
    #[serde(default)]
    pub log_seen: bool,
    /// Heat, power and memory, in plain words.
    #[serde(default)]
    pub readings: String,
    /// The readings point at the card (hot, or its memory full).
    #[serde(default)]
    pub readings_bad: bool,
    /// Minutes the readings cover.
    #[serde(default)]
    pub minutes: i64,
    /// From a CachyPlay report: Protons and recent starts, as its lines.
    #[serde(default)]
    pub from_report: Vec<String>,
}

/// One thing they tried.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Test {
    /// When it was written down (also its key).
    pub at: String,
    /// "Proton 10.0-4"
    #[serde(default)]
    pub proton: String,
    /// Anything else that was different: "async compute off, 60 FPS cap".
    #[serde(default)]
    pub settings: String,
    /// "fine", "froze", "crash" or "unsure".
    #[serde(default)]
    pub result: String,
    #[serde(default)]
    pub minutes: i64,
}

impl Test {
    fn bad(&self) -> bool {
        matches!(self.result.as_str(), "froze" | "crash")
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Friend {
    pub id: String,
    /// What you call them.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub game: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub facts: Facts,
    #[serde(default)]
    pub tests: Vec<Test>,
}

/// What CachyPlay makes of it.
#[derive(Debug, Clone, Serialize)]
pub struct Explained {
    /// "The graphics driver hung (NVIDIA Xid 109)…"
    pub what: String,
    /// "likely", "possible" or "not enough to say"
    pub sure: &'static str,
    pub why: Vec<String>,
    /// What would help, that they haven't sent.
    pub missing: Vec<String>,
    /// The one next thing to do.
    pub next: String,
    /// Next to your own game: the same error, another card.
    pub compared: Vec<String>,
    /// Ready to send.
    pub reply: String,
}

fn dir(paths: &Paths) -> PathBuf {
    paths.data.join("friends")
}

fn file(paths: &Paths, id: &str) -> Result<PathBuf> {
    // The id becomes a file name: only ones made here.
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        bail!("No such friend.");
    }
    Ok(dir(paths).join(format!("{id}.json")))
}

fn short(text: &str, most: usize) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(most)
        .collect()
}

/// Everyone you're helping, newest first.
pub fn all(paths: &Paths) -> Vec<Friend> {
    let mut v: Vec<Friend> = fs::read_dir(dir(paths))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| read_json(&e.path()))
        .collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

pub fn load(paths: &Paths, id: &str) -> Result<Friend> {
    read_json(&file(paths, id)?).context("No such friend.")
}

fn save(paths: &Paths, f: &Friend) -> Result<()> {
    fs::create_dir_all(dir(paths))?;
    write_json(&file(paths, &f.id)?, f)
}

pub fn add(paths: &Paths, name: &str, app_id: &str, game: &str) -> Result<Friend> {
    let name = short(name, 60);
    if name.is_empty() {
        bail!("Give them a name, so you can tell your friends apart.");
    }
    let game = short(game, 100);
    if game.is_empty() {
        bail!("Which game is it about?");
    }
    let mut id = crate::clock::now().timestamp().as_millisecond();
    while file(paths, &id.to_string())?.exists() {
        id += 1;
    }
    let f = Friend {
        id: id.to_string(),
        name,
        app_id: app_id.chars().filter(char::is_ascii_digit).collect(),
        game,
        created: crate::notes::key(crate::clock::now_local()),
        ..Default::default()
    };
    save(paths, &f)?;
    Ok(f)
}

pub fn delete(paths: &Paths, id: &str) -> Result<()> {
    fs::remove_file(file(paths, id)?).context("Couldn't delete it")
}

pub fn add_test(paths: &Paths, id: &str, t: Test) -> Result<Friend> {
    if !["fine", "froze", "crash", "unsure"].contains(&t.result.as_str()) {
        bail!("How did it go?");
    }
    let mut f = load(paths, id)?;
    let mut at = crate::clock::now_local();
    while f.tests.iter().any(|x| x.at == crate::notes::key(at)) {
        at += crate::clock::secs(1);
    }
    f.tests.push(Test {
        at: crate::notes::key(at),
        proton: short(&t.proton, 60),
        settings: short(&t.settings, 200),
        minutes: t.minutes.clamp(0, 24 * 60),
        result: t.result,
    });
    let extra = f.tests.len().saturating_sub(MAX_TESTS);
    f.tests.drain(..extra);
    save(paths, &f)?;
    Ok(f)
}

pub fn remove_test(paths: &Paths, id: &str, at: &str) -> Result<Friend> {
    let mut f = load(paths, id)?;
    f.tests.retain(|t| t.at != at);
    save(paths, &f)?;
    Ok(f)
}

/// Read what they pasted. New facts replace old ones; what isn't in the new text stays.
pub fn add_text(paths: &Paths, id: &str, text: &str) -> Result<Friend> {
    let new = read(text);
    if new == Facts::default() {
        bail!("CachyPlay didn't recognise anything in that. Paste everything the command printed, from its first line.");
    }
    let mut f = load(paths, id)?;
    merge(&mut f.facts, new);
    save(paths, &f)?;
    Ok(f)
}

fn merge(into: &mut Facts, new: Facts) {
    let text = |a: &mut String, b: String| {
        if !b.is_empty() {
            *a = b;
        }
    };
    text(&mut into.card, new.card);
    text(&mut into.driver, new.driver);
    text(&mut into.kernel, new.kernel);
    text(&mut into.screen, new.screen);
    if !new.readings.is_empty() {
        into.readings = new.readings;
        into.readings_bad = new.readings_bad;
        into.minutes = new.minutes;
    }
    if !new.from_report.is_empty() {
        into.from_report = new.from_report;
    }
    into.log_seen |= new.log_seen;
    for e in new.errors {
        if !into
            .errors
            .iter()
            .any(|x| x.when == e.when && x.xid == e.xid)
        {
            into.errors.push(e);
        }
    }
    let extra = into.errors.len().saturating_sub(30);
    into.errors.drain(..extra);
}

/// The command a friend runs. It changes nothing, works in bash, zsh and fish, and leaves out the
/// PC's name, network addresses and the card's ID.
pub fn command() -> &'static str {
    r#"nvidia-smi --query-gpu=name,driver_version --format=csv,noheader; lspci | grep -iE "vga|3d controller" | cut -d: -f3; uname -r; echo "Desktop: $XDG_CURRENT_DESKTOP $XDG_SESSION_TYPE"; awk 'NR==1 || NR%24==0' ~/cachyplay-gpu.csv; tail -n 3 ~/cachyplay-gpu.csv; echo "Driver errors:"; journalctl -k -b --no-pager --no-hostname -g "NVRM: Xid|amdgpu.*(timeout|reset|fault)" | tail -n 20"#
}

/// Optional: the card's readings while they play (NVIDIA).
pub fn recording_command() -> &'static str {
    "nvidia-smi --query-gpu=timestamp,temperature.gpu,power.draw,clocks.gr,memory.used,memory.total --format=csv -l 5 -f ~/cachyplay-gpu.csv"
}

/// The first message to a friend: what to do, and what to answer.
pub fn first_message(f: &Friend) -> String {
    format!(
        "Hi {}! Let's find out why {} does that. Two steps, nothing gets installed or changed:\n\n\
         1. Before you play, run this in a terminal and leave it open (it records temperature, power and memory):\n{}\n\n\
         2. When it freezes or crashes, don't restart the PC yet. Run this in a second terminal and send me everything it prints:\n{}\n\n\
         And tell me:\n\
         - Did the picture freeze while the sound kept going, or did it drop to the desktop?\n\
         - About how long did you play? Online or offline?\n\
         - Which Proton is the game set to, and what's in its launch options in Steam?\n\
         - What did you change last (an update, a setting, a driver)?",
        f.name,
        f.game,
        recording_command(),
        command()
    )
}

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("checked by the tests"))
}

/// Understand a paste: nvidia-smi (its table or its list), uname, the kernel's log, readings.
pub fn read(text: &str) -> Facts {
    static CARD: OnceLock<Regex> = OnceLock::new();
    static DRIVER: OnceLock<Regex> = OnceLock::new();
    static KERNEL: OnceLock<Regex> = OnceLock::new();
    static XID: OnceLock<Regex> = OnceLock::new();
    static AMD: OnceLock<Regex> = OnceLock::new();
    static WHEN: OnceLock<Regex> = OnceLock::new();
    let card = re(
        &CARD,
        r"(?i)\b((?:NVIDIA )?GeForce [GR]TX? ?\d{3,4}(?: ?Ti)?(?: ?SUPER)?(?: Laptop GPU)?|Radeon (?:RX|Pro|R9|R7)[ \w]{2,24}|Intel Arc[ \w]{2,20})",
    );
    let driver = re(
        &DRIVER,
        r"(?i)(?:NVIDIA-SMI |KMD Version: |Driver Version: |x86_64  |GPU, |(?:GTX|RTX) ?\d{4}[^,\n]{0,24}, ?|driver )(\d{3}\.\d{2,3}(?:\.\d{2})?)\b",
    );
    let kernel = re(&KERNEL, r"(?m)^\s*(\d+\.\d+\.\d+[-\w.]*)\s*$");
    let xid = re(&XID, r"Xid \(PCI:[^)]*\): (\d{1,3})(.*)$");
    let amd = re(&AMD, r"(?i)amdgpu.*(timeout|reset|fault)");
    let when = re(
        &WHEN,
        r"^\W*([A-Z][a-z]{2} +\d{1,2} \d{2}:\d{2}:\d{2}|\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2})",
    );
    let mut end = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = &text[..end];
    let mut f = Facts::default();
    if let Some(c) = card.captures(text) {
        f.card = short(&c[1], 60)
            .trim_start_matches("NVIDIA ")
            .trim_start_matches("nvidia ")
            .to_string();
    }
    if let Some(c) = driver.captures(text) {
        f.driver = c[1].to_string();
    }
    if let Some(c) = kernel.captures(text) {
        f.kernel = short(&c[1], 60);
    }
    if text.contains("Xorg") || text.to_ascii_lowercase().contains(" x11") {
        f.screen = "X11".into();
    } else if text.contains("kwin_wayland") || text.to_ascii_lowercase().contains(" wayland") {
        f.screen = "Wayland".into();
    }
    f.log_seen = text.contains("Driver errors:") || text.contains("NVRM:");
    for l in text.lines() {
        let when = when
            .captures(l)
            .map(|c| c[1].to_string())
            .unwrap_or_default();
        if let Some(c) = xid.captures(l) {
            f.errors.push(DriverError {
                when,
                xid: c[1].parse().ok(),
                text: String::new(),
            });
        } else if let Some(c) = amd.captures(l).filter(|_| !l.contains("journalctl")) {
            f.errors.push(DriverError {
                when,
                xid: None,
                text: format!("amdgpu {}", c[1].to_ascii_lowercase()),
            });
        }
    }
    f.log_seen |= !f.errors.is_empty();
    f.errors
        .dedup_by(|a, b| a.when == b.when && a.xid == b.xid && a.text == b.text);
    let samples = gpulog::parse(text);
    if let Some(Verdict { fine, text }) = gpulog::verdict(&samples, None) {
        f.readings = text;
        f.readings_bad = !fine;
        if let (Some(a), Some(b)) = (samples.first(), samples.last()) {
            f.minutes = crate::clock::between(a.at, b.at).as_secs().max(0) / 60;
        }
    }
    f
}

/// Read a friend's CachyPlay bug report (the .zip). Only its summary, the kernel lines and the
/// card's readings are looked at, and only up to a fixed size.
pub fn add_report(paths: &Paths, id: &str, zip: &Path) -> Result<Friend> {
    let file = fs::File::open(zip).with_context(|| format!("opening {}", zip.display()))?;
    let mut z = zip::ZipArchive::new(file).context("That isn't a zip file")?;
    let mut summary = String::new();
    let mut rest = String::new();
    for i in 0..z.len().min(200) {
        let e = z.by_index(i)?;
        let name = e.name()?.rsplit('/').next().unwrap_or("").to_string();
        let into = match name.as_str() {
            "00-summary.md" => &mut summary,
            "kernel-warnings.log" => &mut rest,
            n if n.starts_with("gpu-") && n.ends_with(".csv") => &mut rest,
            _ => continue,
        };
        let mut bytes = Vec::new();
        e.take(MAX_TEXT as u64).read_to_end(&mut bytes)?;
        into.push_str(&String::from_utf8_lossy(&bytes));
        into.push('\n');
    }
    if !summary.starts_with("# CachyPlay bug report") {
        bail!("That zip isn't a CachyPlay bug report.");
    }
    let mut new = read(&format!("{rest}\n{summary}"));
    new.from_report = report_lines(&summary);
    new.log_seen = true;
    let mut f = load(paths, id)?;
    merge(&mut f.facts, new);
    save(paths, &f)?;
    Ok(f)
}

/// The report's lines about Protons and recent starts.
fn report_lines(summary: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut wanted = false;
    for l in summary.lines() {
        if l.starts_with("## ") {
            wanted = l.starts_with("## Recent starts") || l.starts_with("## Protons: set");
        } else if let Some(x) = l.strip_prefix("- ").filter(|_| wanted) {
            if out.len() < 24 {
                out.push(short(&crate::report::redact_patterns(x), 300));
            }
        }
    }
    out
}

/// CachyPlay reports in Downloads, newest first: (name, path).
pub fn reports_here(home: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(std::time::SystemTime, String, String)> = fs::read_dir(home.join("Downloads"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            (n.contains("cachyplay-bug-") && n.ends_with(".zip")).then_some(())?;
            Some((
                e.metadata().ok()?.modified().ok()?,
                n,
                e.path().display().to_string(),
            ))
        })
        .collect();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    v.into_iter().take(5).map(|(_, n, p)| (n, p)).collect()
}

/// What each NVIDIA error means for someone helping, and whether it points at the PC itself.
fn meaning(xid: u32) -> (&'static str, bool) {
    match xid {
        109 | 8 => ("the graphics driver gave up on the game's work after it got stuck. The game can keep running with a frozen picture", false),
        79 => ("the card dropped off the PC. That usually means power, its cable, its slot, heat or a faulty card, not the game", true),
        13 | 31 | 69 => ("the game sent the card something it couldn't do. It can come from the game, Proton, the driver or an unstable overclock", false),
        48 | 63 | 64 | 94 | 95 => ("the card found an error in its own memory, which points at the card", true),
        62 | 74 | 119 | 120 => ("part of the card or its firmware stopped answering", true),
        _ => ("the graphics driver reported a problem", false),
    }
}

fn generation(t: &Test) -> Option<u64> {
    crate::compat::generation_of(&t.proton)
}

/// The next single thing to try, and how to say it.
fn next_step(f: &Friend) -> String {
    let bad: Vec<&Test> = f.tests.iter().filter(|t| t.bad()).collect();
    let main = f.facts.errors.iter().rev().find_map(|e| e.xid);
    if main.is_some_and(|x| meaning(x).1) {
        return "Check the PC itself before the game: take off any overclock or undervolt, reseat the card and its power cable, and watch its temperature. Then play the same way again.".into();
    }
    if f.facts.readings_bad {
        return "Fix what the readings show first (heat, or lower the texture quality if the card's memory was full), then play the same way again.".into();
    }
    let trouble = !bad.is_empty() || !f.facts.errors.is_empty();
    // It works now: leave it alone, and make sure.
    let on = f
        .tests
        .iter()
        .rev()
        .take_while(|t| t.result == "fine")
        .collect::<Vec<_>>();
    if let Some(last) = on.first() {
        let same: Vec<_> = on
            .iter()
            .filter(|t| t.proton == last.proton && t.settings == last.settings)
            .collect();
        let minutes: i64 = same.iter().map(|t| t.minutes).sum();
        let setup = [last.proton.as_str(), last.settings.as_str()]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let setup = if setup.is_empty() {
            "exactly as it is".to_string()
        } else {
            format!("as it is ({setup})")
        };
        return if same.len() >= 2 && minutes >= 60 {
            format!(
                "It holds: {} in {} sessions without a problem. Leave everything {setup}.{}",
                crate::progress::mins_text(minutes * 60),
                same.len(),
                if last.settings.is_empty() && !last.proton.is_empty() {
                    format!(
                        " {} works by itself, so nothing needs to be in the launch options.",
                        last.proton
                    )
                } else {
                    String::new()
                }
            )
        } else {
            format!("Change nothing and keep it {setup}. Play one more session of an hour: two good ones in a row are worth more than one.")
        };
    }
    if !trouble {
        return if f.facts.log_seen {
            "Play until it happens again. While it's still frozen, before restarting the PC, run the command again and send what it prints.".into()
        } else {
            "Run the command right after it happens, before restarting the PC, and send everything it prints.".into()
        };
    }
    let known = crate::knownfixes::for_game(&f.app_id, f.facts.card.contains("GeForce"));
    let tried_generation = |g: u64| f.tests.iter().any(|t| generation(t) == Some(g));
    let rest = "Keep the launch options empty and change nothing else, so you know what made the difference.";
    if let Some(g) = known
        .iter()
        .filter(|k| k.kind == "proton")
        .filter_map(|k| crate::compat::generation_of(&k.tool))
        .find(|g| !tried_generation(*g))
    {
        return format!("Set the game to Valve's Proton {g}.0 (in Steam: Properties › Compatibility; install it from the Library's Tools if it isn't listed). Other players say it runs better on it. {rest}");
    }
    if f.tests.iter().all(|t| t.proton.is_empty()) {
        return "Find out which Proton the game was on when it happened (Properties › Compatibility in Steam), and add it as a test here.".into();
    }
    if let Some(g) = [10, 11, 9].into_iter().find(|g| !tried_generation(*g)) {
        return format!("Try another Proton generation: Proton {g}. {rest}");
    }
    let tried = |word: &str| {
        f.tests
            .iter()
            .any(|t| t.settings.to_ascii_lowercase().contains(word))
    };
    if !tried("async") {
        return "In the game's video settings, turn async compute off if it's on (or on if it's off), and change nothing else.".into();
    }
    if !tried("single_queue") {
        return "Set the launch options to  VKD3D_CONFIG=single_queue %command%  and change nothing else. It can cost some FPS.".into();
    }
    "The usual things are tried. Save what's here with Copy everything and report it: for an NVIDIA hang, on forums.developer.nvidia.com (Linux category).".into()
}

/// The same game on this PC, for comparing.
#[derive(Debug, Clone, Default)]
pub struct Mine {
    pub card: String,
    pub driver: String,
    pub xids: Vec<u32>,
    /// Protons it crashed or froze on.
    pub failed: Vec<String>,
    /// The Proton of the newest start that ran 10 minutes or more without a problem.
    pub good: Option<String>,
}

pub fn mine(ctx: &Ctx, app_id: &str) -> Option<Mine> {
    let g = ctx.steam.find_game(app_id)?;
    // Crashes from CachyPlay's saved history, and no recordings: this answers a button.
    let ev = crate::advice::gather_quick(ctx, &g);
    let crashes: Vec<_> = ev.events.iter().collect();
    let runs = ev.runs(&crashes);
    let named = |r: &crate::history::Run| {
        let t = r.session.tool.as_deref()?;
        Some(ev.builds.exact(t, r.session.start))
    };
    let mut failed: Vec<String> = Vec::new();
    for r in runs
        .iter()
        .filter(|r| r.outcome == crate::history::Outcome::Crashed)
    {
        if let Some(n) = named(r).filter(|n| !failed.contains(n)) {
            failed.push(n);
        }
    }
    let mut xids: Vec<u32> = ev
        .game_events_seen()
        .iter()
        .flat_map(|e| e.faults.iter().filter_map(|f| f.xid))
        .collect();
    xids.sort_unstable();
    xids.dedup();
    Some(Mine {
        card: ev.gpu_model.clone().unwrap_or_default(),
        driver: ev.nvidia_driver.clone().unwrap_or_default(),
        xids,
        failed,
        good: runs
            .iter()
            .rfind(|r| {
                r.outcome == crate::history::Outcome::Played
                    && r.session.duration().is_some_and(|d| d.as_secs() >= 600)
            })
            .and_then(named),
    })
}

fn compare(f: &Friend, m: &Mine) -> Vec<String> {
    let mut out = Vec::new();
    let theirs: Vec<u32> = f.facts.errors.iter().filter_map(|e| e.xid).collect();
    if let Some(x) = m.xids.iter().find(|x| theirs.contains(x)) {
        let other_card = !f.facts.card.is_empty() && !m.card.contains(&f.facts.card);
        out.push(format!(
            "The same error as your {} (Xid {x}){}.",
            f.game,
            if other_card {
                format!(
                    ", on a different card ({}). That makes one bad card unlikely",
                    f.facts.card
                )
            } else {
                String::new()
            }
        ));
    }
    if !f.facts.driver.is_empty() && f.facts.driver == m.driver {
        out.push(format!("You both have NVIDIA driver {}.", m.driver));
    }
    let bad = |g: u64| f.tests.iter().any(|t| t.bad() && generation(t) == Some(g));
    let shared: Vec<u64> = m
        .failed
        .iter()
        .filter_map(|p| crate::compat::generation_of(p))
        .filter(|g| bad(*g))
        .collect();
    if let Some(g) = shared.first() {
        out.push(format!("It failed on Proton {g} for both of you."));
    }
    if let Some(good) = &m.good {
        let theirs = f
            .tests
            .iter()
            .rev()
            .find(|t| t.result == "fine" && crate::advice::same_tool(&t.proton, good));
        out.push(match theirs {
            Some(_) => format!("{good} ran well for both of you."),
            None => format!("Your last good session was on {good}."),
        });
    }
    out
}

/// Two or more different things changed between a failed test and a good one.
fn changed_too_much(f: &Friend) -> Option<String> {
    let w =
        f.tests.windows(2).rev().find(|w| {
            w[0].bad() != w[1].bad() && w[0].result != "unsure" && w[1].result != "unsure"
        })?;
    (w[0].proton != w[1].proton && w[0].settings != w[1].settings).then(|| {
        "Between the last failure and the last good run, the Proton and the settings both changed, so it isn't clear which one helped.".to_string()
    })
}

pub fn explain(f: &Friend, mine: Option<&Mine>) -> Explained {
    let facts = &f.facts;
    let froze = f.tests.iter().any(|t| t.result == "froze");
    let bad = f.tests.iter().filter(|t| t.bad()).count();
    let newest = facts.errors.iter().rev().find(|e| e.xid.is_some());
    let (what, sure) = if let Some((e, x)) = newest.and_then(|e| Some((e, e.xid?))) {
        let (m, _) = meaning(x);
        let when = if e.when.is_empty() {
            String::new()
        } else {
            format!(" at {} (their clock)", e.when)
        };
        (format!("NVIDIA Xid {x}{when}: {m}."), "likely")
    } else if let Some(e) = facts.errors.last() {
        (
            format!("The AMD graphics driver logged a problem ({}): it had to recover the card while the game ran.", e.text),
            "likely",
        )
    } else if froze && facts.log_seen {
        ("The picture froze and the driver logged nothing. That can be the driver, Proton or the game waiting on something.".into(), "possible")
    } else if bad > 0 && facts.log_seen {
        ("The game stopped without a graphics driver error, so look at the game, Proton or the PC's memory (RAM) before the card.".into(), "possible")
    } else {
        (
            "Not enough yet to say what's wrong.".into(),
            "not enough to say",
        )
    };
    let mut why = Vec::new();
    let pc: Vec<String> = [
        (!facts.card.is_empty()).then(|| facts.card.clone()),
        (!facts.driver.is_empty()).then(|| format!("driver {}", facts.driver)),
        (!facts.kernel.is_empty()).then(|| format!("kernel {}", facts.kernel)),
        (!facts.screen.is_empty()).then(|| facts.screen.clone()),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !pc.is_empty() {
        why.push(format!("Their PC: {}.", pc.join(", ")));
    }
    if facts.errors.len() > 1 {
        why.push(format!(
            "{} driver errors in what they sent.",
            facts.errors.len()
        ));
    }
    if !facts.readings.is_empty() {
        why.push(if facts.minutes > 0 {
            format!(
                "{} Recorded for {}.",
                facts.readings,
                crate::progress::mins_text(facts.minutes * 60)
            )
        } else {
            facts.readings.clone()
        });
    }
    why.extend(changed_too_much(f));
    let mut missing = Vec::new();
    if !facts.log_seen {
        missing.push("What the command prints right after it freezes or crashes, before they restart the PC.".to_string());
    }
    if facts.readings.is_empty() {
        missing.push("The card's readings while they play, to rule out heat and memory.".into());
    }
    if f.tests.is_empty() {
        missing.push(
            "What they've tried and how it went: which Proton, and froze, crashed or fine.".into(),
        );
    } else if f.tests.iter().any(|t| t.proton.is_empty()) {
        missing.push("Which Proton each test was on.".into());
    }
    let next = next_step(f);
    let compared = mine.map(|m| compare(f, m)).unwrap_or_default();
    let mut reply = String::new();
    if sure != "not enough to say" {
        reply.push_str(&format!("Here's what it looks like: {what}\n\n"));
    }
    if !facts.readings.is_empty() {
        reply.push_str(&format!("{}\n\n", facts.readings));
    }
    reply.push_str(&format!("Next: {next}"));
    if !facts.log_seen || bad > 0 {
        reply.push_str(&format!(
            "\n\nIf it happens again, before you restart the PC, run this and send me what it prints:\n{}",
            command()
        ));
    }
    Explained {
        what,
        sure,
        why,
        missing,
        next,
        compared,
        reply,
    }
}

/// Everything about a friend's case as text, to send to someone who can help further.
pub fn as_text(f: &Friend, e: &Explained) -> String {
    let mut s = format!(
        "{} (someone else's PC)\n\n{} [{}]\n",
        f.game, e.what, e.sure
    );
    let mut list = |title: &str, items: &[String]| {
        if !items.is_empty() {
            s.push_str(&format!("\n{title}\n"));
            for i in items {
                s.push_str(&format!("- {i}\n"));
            }
        }
    };
    list("What they sent", &e.why);
    let errors: Vec<String> = f
        .facts
        .errors
        .iter()
        .map(|x| {
            let what = x.xid.map_or(x.text.clone(), |n| format!("NVIDIA Xid {n}"));
            format!("{} {what}", x.when)
        })
        .collect();
    list("Driver errors", &errors);
    let tests: Vec<String> = f.tests.iter().map(test_line).collect();
    list("Tried", &tests);
    list("From their CachyPlay report", &f.facts.from_report);
    list("Compared with my PC", &e.compared);
    list("Missing", &e.missing);
    s.push_str(&format!("\nNext: {}\n", e.next));
    s
}

/// "Proton 10.0-4, async compute off: ran fine, 45 min"
pub fn test_line(t: &Test) -> String {
    let setup = [t.proton.as_str(), t.settings.as_str()]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let result = match t.result.as_str() {
        "fine" => "ran fine",
        "froze" => "picture froze",
        "crash" => "crashed",
        _ => "not sure how it ended",
    };
    let long = if t.minutes > 0 {
        format!(", {}", crate::progress::mins_text(t.minutes * 60))
    } else {
        String::new()
    };
    format!(
        "{}: {result}{long}",
        if setup.is_empty() {
            "Unknown setup"
        } else {
            &setup
        }
    )
}

/// The day a test was written down, for lists.
pub fn when(at: &str) -> Option<DateTime> {
    crate::clock::parse(at, KEY)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a real friend sent on 27 December (made anonymous): the recording, the card and the
    /// kernel's log, with a line about the network card that isn't a graphics error.
    const SENT: &str = "timestamp, temperature.gpu, power.draw [W], clocks.current.graphics [MHz], memory.used [MiB], memory.total [MiB]
2026/12/27 09:42:47.231, 57.06, 78.95 W, 1950 MHz, 3253 MiB, 12288 MiB
2026/12/27 09:44:47.248, 66.47, 136.63 W, 1927 MHz, 3575 MiB, 12288 MiB
2026/12/27 10:16:47.548, 69.00, 128.96 W, 1912 MHz, 7561 MiB, 12288 MiB
2026/12/27 10:18:47.565, 7
2026/12/27 10:18:42.564, 70.22, 133.75 W, 1912 MHz, 7557 MiB, 12288 MiB
2026/12/27 10:18:47.565, 7name, driver_version
NVIDIA GeForce RTX 3060, 620.85.02
7.4.0-6-cachyos
Dec 27 09:23:10 somepc kernel: r8169 0000:04:00.0 eth0: RTL8125B, 02:00:5e:10:00:01, XID 641, IRQ 77 (1 total)
Dec 27 09:23:12 somepc kernel: NVRM: loading NVIDIA UNIX Open Kernel Module for x86_64  620.85.02  Release Build
Dec 27 09:37:19 somepc kernel: NVRM: GPU at PCI:0000:06:00: GPU-6f1e2a3b-1111-2222-3333-444455556666
Dec 27 09:37:19 somepc kernel: NVRM: Xid (PCI:0000:06:00): 109, pid=9171, name=00 MAIN, channel 0x00000025, errorString CTX SWITCH TIMEOUT, Info 0x2c025
";

    fn test(proton: &str, settings: &str, result: &str, minutes: i64) -> Test {
        Test {
            at: format!("{proton}{settings}{minutes}"),
            proton: proton.into(),
            settings: settings.into(),
            result: result.into(),
            minutes,
        }
    }

    fn halo() -> Friend {
        Friend {
            id: "1".into(),
            name: "Sam".into(),
            app_id: "1240440".into(),
            game: "Halo Infinite".into(),
            facts: read(SENT),
            ..Default::default()
        }
    }

    #[test]
    fn reads_what_a_friend_really_sent() {
        let f = read(SENT);
        assert_eq!(f.card, "GeForce RTX 3060");
        assert_eq!(f.driver, "620.85.02");
        assert_eq!(f.kernel, "7.4.0-6-cachyos");
        assert_eq!(
            f.errors.len(),
            1,
            "the network card's XID isn't a graphics error"
        );
        assert_eq!(f.errors[0].xid, Some(109));
        assert_eq!(f.errors[0].when, "Dec 27 09:37:19");
        assert!(f.readings.contains("7.4 of 12.0 GB"), "{}", f.readings);
        assert!(!f.readings_bad);
        assert_eq!(f.minutes, 35);
        // Nothing that says who they are is kept.
        let kept = serde_json::to_string(&f).unwrap();
        for private in ["somepc", "02:00:5e", "6f1e2a3b", "9171"] {
            assert!(!kept.contains(private), "{private} in {kept}");
        }
    }

    #[test]
    fn reads_nvidia_smis_table_and_amd_errors() {
        let f = read("| NVIDIA-SMI 620.85.02              KMD Version: 620.85.02     CUDA UMD Version: 13.5     |\n|   0  NVIDIA GeForce RTX 5090        Off |   00000000:01:00.0  On |\n|    0   N/A  N/A     857      G   /usr/lib/Xorg   471MiB |\n");
        assert_eq!(
            (f.card.as_str(), f.driver.as_str()),
            ("GeForce RTX 5090", "620.85.02")
        );
        assert_eq!(f.screen, "X11");
        assert!(!f.log_seen);
        let f = read(" Advanced Micro Devices, Inc. [AMD/ATI] Navi 31 [Radeon RX 7900 XTX] (rev c8)\nDriver errors:\nDec 27 10:00:00 kernel: amdgpu 0000:03:00.0: amdgpu: ring gfx_0.0.0 timeout, signaled seq=1\n");
        assert_eq!(f.card, "Radeon RX 7900 XTX");
        assert_eq!(f.errors.len(), 1);
        assert_eq!(f.errors[0].xid, None);
        assert_eq!(read("hello, how are you?\n"), Facts::default());
        assert_eq!(read(""), Facts::default());
    }

    #[test]
    fn suggests_one_thing_at_a_time_and_stops_when_it_works() {
        let mut f = halo();
        f.tests = vec![test("GE-Proton11-11", "", "froze", 14)];
        let e = explain(&f, None);
        assert!(
            e.what.starts_with("NVIDIA Xid 109 at Dec 27 09:37:19"),
            "{}",
            e.what
        );
        assert_eq!(e.sure, "likely");
        assert!(e.next.contains("Valve's Proton 10.0"), "{}", e.next);
        assert!(e.reply.contains(&e.next) && e.reply.contains("journalctl"));
        // One good run: change nothing, and make sure.
        f.tests
            .push(test("Proton 10.0-4", "async compute on", "fine", 45));
        let e = explain(&f, None);
        assert!(e.next.starts_with("Change nothing"), "{}", e.next);
        assert!(e
            .why
            .iter()
            .any(|w| w.contains("isn't clear which one helped")));
        f.tests
            .push(test("Proton 10.0-4", "async compute on", "fine", 60));
        let e = explain(&f, None);
        assert!(
            e.next.starts_with("It holds: 1 h 45 min in 2 sessions"),
            "{}",
            e.next
        );
        // Nothing added: say that the Proton is all it takes.
        let mut plain = f.clone();
        plain.tests = vec![
            test("Proton 10.0-4", "", "fine", 45),
            test("Proton 10.0-4", "", "fine", 60),
        ];
        let e = explain(&plain, None);
        assert!(
            e.reply.contains(
                "Proton 10.0-4 works by itself, so nothing needs to be in the launch options"
            ),
            "{}",
            e.reply
        );
        // It froze after all: on to what hasn't been tried.
        f.tests
            .push(test("Proton 10.0-4", "async compute on", "froze", 20));
        assert!(explain(&f, None).next.contains("Proton 9"));
        f.tests.push(test("Proton 9.0-4", "", "froze", 20));
        assert!(explain(&f, None).next.contains("single_queue"));
    }

    #[test]
    fn the_pc_itself_comes_first_when_the_error_points_there() {
        let mut f = halo();
        f.facts.errors[0].xid = Some(79);
        let e = explain(&f, None);
        assert!(e.what.contains("dropped off the PC"));
        assert!(e.next.starts_with("Check the PC itself"));
        // Nothing sent yet: it says so instead of guessing.
        let e = explain(
            &Friend {
                facts: Facts::default(),
                ..halo()
            },
            None,
        );
        assert_eq!(e.sure, "not enough to say");
        assert_eq!(e.missing.len(), 3);
        assert!(!e.reply.contains("looks like"));
    }

    #[test]
    fn compares_with_your_own_game() {
        let mut f = halo();
        f.tests = vec![
            test("GE-Proton11-11", "", "froze", 14),
            test("Proton 10.0-4", "", "fine", 45),
        ];
        let m = Mine {
            card: "NVIDIA GeForce RTX 5090".into(),
            driver: "620.85.02".into(),
            xids: vec![109],
            failed: vec!["GE-Proton11-11".into()],
            good: Some("Proton 10.0-4".into()),
        };
        let c = explain(&f, Some(&m)).compared.join(" ");
        assert!(c.contains("The same error as your Halo Infinite (Xid 109), on a different card (GeForce RTX 3060)"), "{c}");
        assert!(c.contains("You both have NVIDIA driver 620.85.02."), "{c}");
        assert!(c.contains("It failed on Proton 11 for both of you."), "{c}");
        assert!(c.contains("Proton 10.0-4 ran well for both of you."), "{c}");
        let text = as_text(&f, &explain(&f, Some(&m)));
        assert!(!text.contains("Sam"), "the friend's name stays here");
        assert!(text.contains("Proton 10.0-4: ran fine, 45 min"), "{text}");
    }

    #[test]
    fn a_friend_is_kept_apart_and_can_be_deleted() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        assert!(add(&p, " ", "", "Halo").is_err());
        let a = add(&p, "Sam", "1240440", "Halo Infinite").unwrap();
        let b = add(&p, "Alex", "", "Some game").unwrap();
        assert_ne!(a.id, b.id);
        assert!(add_text(&p, &a.id, "good morning").is_err());
        add_text(&p, &a.id, SENT).unwrap();
        // The same again adds nothing twice.
        assert_eq!(add_text(&p, &a.id, SENT).unwrap().facts.errors.len(), 1);
        let f = add_test(&p, &a.id, test("Proton 10.0-4", "", "fine", 45)).unwrap();
        assert_eq!(f.tests.len(), 1);
        assert!(add_test(&p, &a.id, test("x", "", "exploded", 1)).is_err());
        assert!(remove_test(&p, &a.id, &f.tests[0].at)
            .unwrap()
            .tests
            .is_empty());
        assert_eq!(all(&p).len(), 2);
        // Only the friends folder is written.
        let written: Vec<_> = fs::read_dir(&p.data)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(written, ["friends"]);
        delete(&p, &a.id).unwrap();
        assert_eq!(all(&p).len(), 1);
        for bad in ["../x", "", "1/2", "a"] {
            assert!(load(&p, bad).is_err() && delete(&p, bad).is_err());
        }
    }

    #[test]
    fn opens_a_cachyplay_report_and_nothing_else() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        let f = add(&p, "Sam", "1240440", "Halo Infinite").unwrap();
        let zip_of = |name: &str, summary: &str| {
            let path = t.path().join(name);
            let mut z = zip::ZipWriter::new(fs::File::create(&path).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            use std::io::Write;
            for (n, body) in [
                ("r/00-summary.md", summary),
                ("r/logs/kernel-warnings.log", SENT),
                ("r/../../evil.sh", "rm -rf"),
            ] {
                z.start_file(n, o).unwrap();
                z.write_all(body.as_bytes()).unwrap();
            }
            z.finish().unwrap();
            path
        };
        let good = zip_of(
            "a.zip",
            "# CachyPlay bug report\n\n## Protons: set, ran on and tried\n\n- Set to now: Proton 10.0-4\n- Tried: Proton 11 only.\n\n## Other\n\n- not this\n",
        );
        let f2 = add_report(&p, &f.id, &good).unwrap();
        assert_eq!(f2.facts.from_report.len(), 2);
        assert_eq!(f2.facts.errors[0].xid, Some(109));
        assert!(!t.path().join("evil.sh").exists());
        assert!(add_report(&p, &f.id, &zip_of("b.zip", "# Something else\n")).is_err());
        fs::write(t.path().join("c.zip"), "no zip").unwrap();
        assert!(add_report(&p, &f.id, &t.path().join("c.zip")).is_err());
    }

    #[test]
    fn the_commands_only_read_and_leave_out_private_things() {
        let c = command();
        assert!(c.contains("--no-hostname") && c.contains("NVRM: Xid"));
        for no in ["sudo", "rm ", "curl", ">", "uuid", "serial"] {
            assert!(!c.contains(no), "{no}");
        }
        let m = first_message(&halo());
        assert!(m.contains(c) && m.contains(recording_command()));
        assert_eq!(c.lines().count(), 1);
    }
}
