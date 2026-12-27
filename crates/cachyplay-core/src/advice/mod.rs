// SPDX-License-Identifier: GPL-3.0-or-later
//! Fix suggestions, worked out on your PC from the evidence CachyPlay collects. No AI, no network:
//! each suggestion is a fixed rule ("GPU crashes in several games + an always-on Vulkan add-on →
//! try the game without that add-on"), and each one lists the evidence that triggered it.
//!
//! Suggestions that only touch one game (environment variables, game arguments) can be applied with
//! one click and undone any time. Suggestions that would change the whole system (drivers, kernels,
//! GPU clocks) are explained as steps, never done automatically.

mod driver;
mod insights;
mod proton;
mod rules;
mod summary;
#[cfg(test)]
mod tests;

pub use driver::*;
pub use insights::*;
use proton::*;
pub use proton::{same_tool, works_by_itself, ByItself};
pub use rules::*;
pub use summary::*;

use crate::clock::DateTime;
use crate::crashmatch::{self, CrashEvent};
use crate::evidence::DriverUpdate;
use crate::fixes::{Fix, GameFixes};
use crate::history;
use crate::vklayers::{self, Layer};
use crate::wrapper::LaunchRecord;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Everything the rules look at, for one game.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub app_id: String,
    pub game_name: String,
    /// Steam's last update of the game.
    pub game_updated: Option<DateTime>,
    /// All GPU crashes (any game), newest first.
    pub events: Vec<CrashEvent>,
    /// AppID → game name, for crashes in other games.
    pub names: BTreeMap<String, String>,
    pub layers: Vec<Layer>,
    pub driver_updates: Vec<DriverUpdate>,
    /// Rule ids that matched in this game's own logs (Proton log, Unity Player.log).
    pub log_findings: Vec<String>,
    pub has_proton_log: bool,
    /// When that Proton log was written: one older than the latest crash is from an earlier start.
    pub proton_log_written: Option<DateTime>,
    /// Which DirectX translation layer the Proton log shows: "dxvk" or "vkd3d".
    pub proton_layer: Option<String>,
    pub is_unity: bool,
    /// The game's engine, from its files: decides which spelling of an option it reads.
    pub engine: crate::engine::Engine,
    /// Frame-time recordings of this game, oldest first.
    pub performance: Vec<crate::perf::Recorded>,
    pub uses_proton: bool,
    pub launches: Vec<LaunchRecord>,
    pub fixes: GameFixes,
    pub cachyplay_on: bool,
    /// Set to CachyPlay in Steam's Compatibility menu: CachyPlay picks the Proton, and switching
    /// takes effect from the next start with Steam open.
    pub on_compat_tool: bool,
    /// The game runs its own Linux version ("the game's Linux version, in Steam Linux Runtime 1.0
    /// (scout)"), not Proton: Proton-only advice doesn't apply.
    pub native_linux: Option<String>,
    /// Kernels installed besides the running one that can be booted to test (with an NVIDIA
    /// module, on an NVIDIA PC).
    pub other_kernels: Vec<crate::kernels::OtherKernel>,
    /// The graphics card's model ("NVIDIA GeForce RTX 5090"), when the NVIDIA driver says.
    pub gpu_model: Option<String>,
    /// The running NVIDIA driver's version ("580.105.08"). Every installed kernel loads this same
    /// version (they share nvidia-utils), so booting another kernel doesn't test another driver.
    pub nvidia_driver: Option<String>,
    /// CachyPlay's compatibility tool is installed in Steam (so a game can be set to it).
    pub compat_tool_installed: bool,
    /// Steam's own record of this game's play (last start, minutes in all): it reaches back
    /// further than the session log below. None when it wasn't read.
    pub steam_play: Option<crate::steam::PlayRecord>,
    /// Steam's session log, all games (start, end, compatibility tool).
    pub sessions: Vec<crashmatch::Session>,
    /// The user's own launch options for this game (without CachyPlay's part).
    pub user_options: String,
    /// Compatibility tools installed on this PC.
    pub tools: Vec<crate::compat::Tool>,
    /// The tool this game is forced to in Steam (internal name), if any.
    pub forced_tool: Option<String>,
    /// The newest GE-Proton release seen on GitHub (from the last daily check; no network here).
    pub ge_release: Option<crate::protonnews::GeRelease>,
    /// The tool CachyPlay switched this game to, if it did.
    pub switched_tool: Option<String>,
    /// What the game's Unity log says (graphics mode, frame generation, version).
    pub unity: Option<crate::insights::UnityInfo>,
    /// The graphics mode in each of the game's own logs (Player.log, Player-prev.log), with when
    /// the log was last written: one for each of the last two starts.
    pub run_graphics: Vec<(crate::clock::DateTime, String)>,
    pub anti_cheat: Option<crate::insights::AntiCheat>,
    /// Other games that ran long and clean recently, and how they're set up.
    pub working: Vec<crate::insights::WorkingGame>,
    /// When CachyPlay switched the compatibility tool.
    pub switched_at: Option<DateTime>,
    /// What the player said about each start ("What happened?").
    pub notes: crate::notes::RunNotes,
    /// The time to judge "now" by (tests set it; None means the clock).
    pub now: Option<DateTime>,
    /// Fixes that worked for other games on this PC: (game name, fix id, why they're similar).
    pub worked_elsewhere: Vec<(String, String, String)>,
    /// The graphics card during recorded starts: (when the start began, heat, power and memory).
    pub cards: Vec<(DateTime, crate::gpulog::Verdict)>,
    /// The exact builds each Proton had, and since when.
    pub builds: crate::protonbuilds::Builds,
    /// Every change tried for this game, including undone ones.
    pub tries: crate::tries::Tries,
    /// Games (any, on this PC) that run once NVIDIA's raw access chains are switched off.
    pub nvidia_switch_helped: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Not applied yet.
    #[default]
    New,
    /// Applied; no launch since.
    Applied,
    /// Applied, and the game has run normally since.
    Worked,
    /// Applied, but the game crashed again since.
    DidntHelp,
}

#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    /// Strong, specific evidence points here.
    Likely,
    /// Worth trying; the evidence fits but doesn't prove it.
    #[default]
    Possible,
    /// A guess or a general tip; not enough information to say.
    Unsure,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Suggestion {
    pub id: String,
    pub title: String,
    /// The facts that triggered this suggestion, in plain English.
    pub why: Vec<String>,
    /// One-click, undoable change for this game only.
    pub fix: Option<Fix>,
    /// Steps for things CachyPlay won't change by itself (system-wide).
    pub steps: Vec<String>,
    pub status: Status,
    /// Lower comes first.
    pub priority: u8,
    /// A compatibility tool to switch this game to with one click (needs Steam closed).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switch_tool: Option<crate::compat::Tool>,
    /// Applied, played since, and the player hasn't said whether it helped: ask "Did it work?".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub ask_verdict: bool,
    /// How sure CachyPlay is: "likely", "possible" or "unsure".
    pub confidence: Confidence,
    /// CachyPlay already switched the tool; offer Undo.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub switched: bool,
    /// What would prove this is the cause.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<String>,
    /// A one-click action that isn't a launch setting ("reset_shader_cache").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// A bigger change to the PC (like going back to an older driver): shown last, never automatic.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub big_step: bool,
    /// Ruled out for this game earlier; offer "Try again".
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub try_again: bool,
    /// Already in the game's own Steam launch options, so CachyPlay doesn't need to add it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub in_steam: bool,
    /// Offered before any problem, because similar games on this PC needed it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub heads_up: bool,
}

impl Evidence {
    /// This game's starts with outcomes, using what the player said about short ones.
    pub fn runs<'a>(
        &'a self,
        crashes: &[&crate::crashmatch::CrashEvent],
    ) -> Vec<crate::history::Run<'a>> {
        crate::history::runs_noted(&self.sessions, &self.app_id, crashes, &self.notes)
    }

    /// An NVIDIA card (its driver answered, or its crashes are NVIDIA's).
    pub fn nvidia(&self) -> bool {
        self.nvidia_driver.is_some()
            || self
                .gpu_model
                .as_deref()
                .is_some_and(|m| m.to_ascii_lowercase().contains("nvidia"))
            || self
                .game_events()
                .iter()
                .any(|e| e.faults.iter().any(|f| f.xid.is_some()))
    }

    /// What other players found for this game (see knownfixes.rs).
    pub fn known(&self) -> Vec<crate::knownfixes::Known> {
        crate::knownfixes::for_game(&self.app_id, self.nvidia())
    }

    /// The player said it froze, in the last 30 days.
    pub fn froze(&self) -> bool {
        self.notes.notes.iter().any(|(at, n)| {
            n.kind == "froze"
                && crate::clock::parse(at, "%Y-%m-%dT%H:%M:%S")
                    .is_some_and(|t| crate::clock::between(t, self.now()) < crate::clock::days(30))
        })
    }

    pub fn now(&self) -> DateTime {
        self.now.unwrap_or_else(crate::clock::now_local)
    }

    /// This game's graphics driver crashes.
    pub fn game_events_seen(&self) -> Vec<&CrashEvent> {
        self.game_events()
    }

    fn game_events(&self) -> Vec<&CrashEvent> {
        self.events
            .iter()
            .filter(|e| e.app_id.as_deref() == Some(self.app_id.as_str()))
            .collect()
    }

    /// Names of the different programs that hit GPU errors.
    fn crashed_programs(&self) -> Vec<String> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for e in &self.events {
            // Display errors aren't crashes; they're listed apart in reports.
            // Steam's shader pre-compiler works for a game and runs just before it starts: it
            // isn't another program crashing.
            if e.app_id.is_none()
                && e.faults
                    .first()
                    .and_then(|f| f.process.as_deref())
                    .is_some_and(crashmatch::is_shader_precompiler)
            {
                continue;
            }
            if crashmatch::display_only(e)
                || !seen.insert(crashmatch::program_key_near(e, &self.sessions))
            {
                continue;
            }
            out.push(match &e.app_id {
                Some(id) => self
                    .names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| format!("AppID {id}")),
                None => {
                    let proc = e.faults[0].process.clone().unwrap_or_default();
                    if crashmatch::is_shader_precompiler(&proc) {
                        "Steam's shader pre-compiler (fossilize_replay)".to_string()
                    } else if proc.is_empty() || proc == "?" || proc == "<unknown>" {
                        "a program the log doesn't name".to_string()
                    } else {
                        format!("a program named \"{proc}\"")
                    }
                }
            });
        }
        out
    }

    /// When a fix applied at `applied` ran clean and then a driver update broke the game: the
    /// time of that update. Crashes after it say nothing about the fix.
    pub(crate) fn driver_broke_after(&self, applied: DateTime) -> Option<DateTime> {
        let s = driver::streak(self)?;
        let u = s.driver_change?;
        (applied < s.last_good).then_some(u.at)
    }

    /// Clean runs (5 minutes or more, no crash) since `applied`, before any driver update that
    /// broke the game: how much a fix has proved.
    pub(crate) fn clean_runs_since(&self, applied: DateTime) -> usize {
        let cut = self.driver_broke_after(applied);
        let all: Vec<&CrashEvent> = self.events.iter().collect();
        self.runs(&all)
            .iter()
            .filter(|r| r.session.start > applied && cut.is_none_or(|c| r.session.start < c))
            .filter(|r| matches!(r.outcome, history::Outcome::Played | history::Outcome::Ok))
            .filter(|r| r.session.duration().is_some_and(|d| d.as_secs() >= 5 * 60))
            .count()
    }

    pub(crate) fn status_of(&self, id: &str) -> Status {
        let Some(fix) = self.fixes.fixes.iter().find(|f| f.id == id) else {
            // Undone, but tried before and ruled out for this game: stays crossed off. So does one
            // the game crashed with while it was on, even if that wasn't noted when it was undone.
            let crashed_while_on = self
                .tries
                .tries
                .iter()
                .rev()
                .find(|t| t.id == id)
                .is_some_and(|t| {
                    t.on().is_some_and(|on| {
                        self.game_events()
                            .iter()
                            .any(|e| e.at > on && t.off().is_none_or(|off| e.at < off))
                    })
                });
            return if self.tries.ruled_out(id).is_some() || crashed_while_on {
                Status::DidntHelp
            } else {
                Status::New
            };
        };
        if self.tries.ruled_out(id).is_some_and(|t| t.off_at.is_none()) {
            return Status::DidntHelp;
        }
        match fix.verdict {
            Some(true) => return Status::Worked,
            Some(false) => return Status::DidntHelp,
            None => {}
        }
        // A launch that's still going says nothing yet.
        let since: Vec<&LaunchRecord> = self
            .launches
            .iter()
            .filter(|l| l.started_at > fix.applied_at && !l.running)
            .collect();
        let applied_at = crate::clock::wall(&fix.applied_at);
        // Crashes that began with a later driver update, after the fix had run clean, don't
        // count against the fix: the driver changed, not the fix.
        let cut = applied_at.and_then(|t| self.driver_broke_after(t));
        let before_cut = |at: DateTime| cut.is_none_or(|c| at < c);
        let crashed_since = applied_at.is_some_and(|t| {
            self.game_events()
                .iter()
                .any(|e| e.at > t && before_cut(e.at))
        });
        let froze = self.froze();
        // Starts in Steam's log count too, even when CachyPlay was off for them.
        let steam_runs: Vec<&crashmatch::Session> = self
            .sessions
            .iter()
            .filter(|s| s.app_id == self.app_id && applied_at.is_some_and(|t| s.start > t))
            .filter(|s| s.duration().is_some_and(|d| d.as_secs() >= history::SHORT))
            // In a game that froze, a start nobody answered for proves nothing.
            .filter(|s| !froze || self.notes.get(s.start).is_some_and(|n| n.kind == "fine"))
            .collect();
        // A short start without a crash proves nothing (the player may have closed it); only a
        // crash, or the player saying it went wrong, counts against the fix.
        let bad_note = self.sessions.iter().any(|s| {
            s.app_id == self.app_id
                && applied_at.is_some_and(|t| s.start > t)
                && before_cut(s.start)
                && self
                    .notes
                    .get(s.start)
                    .is_some_and(|n| n.graphics_problem())
        });
        if crashed_since || bad_note {
            Status::DidntHelp
        } else if !steam_runs.is_empty()
            || !froze
                && since
                    .iter()
                    .any(|l| l.runtime_secs >= history::SHORT as f64)
        {
            Status::Worked
        } else {
            Status::Applied
        }
    }
}

fn fix(id: &str, label: &str, env: &[(&str, &str)], args: &[&str], temporary: bool) -> Fix {
    Fix {
        id: id.into(),
        label: label.into(),
        env: env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        args: args.iter().map(|a| a.to_string()).collect(),
        applied_at: String::new(),
        temporary,
        verdict: None,
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}
