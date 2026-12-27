// SPDX-License-Identifier: GPL-3.0-or-later
//! What the player said about a start: "What happened?" (ran fine, stutter, graphics glitches,
//! crashed, froze, network lag) and whether it was online. Stored per game, keyed by the start time.

use crate::manage::{read_json, write_json};
use crate::paths::Paths;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub const KINDS: &[&str] = &[
    "fine",
    "black_screen",
    "stutter",
    "glitches",
    "crash",
    "froze",
    "network",
    "quit",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RunNote {
    /// One of [`KINDS`], or empty when only "online" was answered.
    #[serde(default)]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<bool>,
    /// What you saw, in your words ("picture froze on match load, sound kept going").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
}

/// A change you made yourself, outside CachyPlay ("removed the high-res texture DLC"), with when.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MyChange {
    /// "2026-12-06T08:30:00"
    pub at: String,
    pub text: String,
}

/// The game's own settings as the player wrote them down ("async compute off, 240 FPS limit"),
/// from this time on: CachyPlay can't read them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct InGame {
    /// "2026-12-06T08:30:00"
    pub at: String,
    pub text: String,
}

impl RunNote {
    /// A problem with the game's graphics (network lag doesn't count against a graphics fix).
    pub fn graphics_problem(&self) -> bool {
        matches!(
            self.kind.as_str(),
            "stutter" | "glitches" | "crash" | "froze" | "black_screen"
        )
    }
    /// The game stopped working in this start: it crashed, froze or never showed a picture.
    pub fn stopped(&self) -> bool {
        matches!(self.kind.as_str(), "crash" | "froze" | "black_screen")
    }
    pub fn describe(&self) -> Option<&'static str> {
        Some(match self.kind.as_str() {
            "fine" => "You said it ran fine",
            "black_screen" => "You said the screen stayed black",
            "stutter" => "You said it stuttered",
            "glitches" => "You said the graphics glitched",
            "crash" => "You said it crashed",
            "froze" => "You said the picture froze",
            "network" => "You said it was network lag",
            "quit" => "You said you closed it yourself",
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RunNotes {
    /// Start time ("2026-11-25T19:20:06") → note.
    #[serde(default)]
    pub notes: BTreeMap<String, RunNote>,
    /// The problem only happens online, so only online starts count as clean runs.
    #[serde(default)]
    pub online_only: bool,
    /// Changes you made yourself, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub my_changes: Vec<MyChange>,
    /// The game's own settings over time, oldest first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub in_game: Vec<InGame>,
}

impl RunNotes {
    pub fn get(&self, start: crate::clock::DateTime) -> Option<&RunNote> {
        self.notes.get(&key(start))
    }

    /// The game's own settings as they were for a start, as the player wrote them.
    pub fn in_game_at(&self, start: crate::clock::DateTime) -> Option<&str> {
        let at = key(start);
        self.in_game
            .iter()
            .rev()
            .find(|g| g.at <= at)
            .map(|g| g.text.as_str())
            .filter(|t| !t.is_empty())
    }
}

pub fn key(start: crate::clock::DateTime) -> String {
    start.strftime("%Y-%m-%dT%H:%M:%S").to_string()
}

fn file(paths: &Paths, app_id: &str) -> PathBuf {
    paths.data.join("run-notes").join(format!("{app_id}.json"))
}

pub fn load(paths: &Paths, app_id: &str) -> RunNotes {
    read_json(&file(paths, app_id)).unwrap_or_default()
}

/// Save what happened in one start. `kind` may be empty to answer only "online?".
pub fn set(
    paths: &Paths,
    app_id: &str,
    start: &str,
    kind: &str,
    online: Option<bool>,
) -> Result<RunNotes> {
    if !kind.is_empty() && !KINDS.contains(&kind) {
        bail!("unknown answer {kind:?}");
    }
    let mut n = load(paths, app_id);
    let e = n.notes.entry(start.to_string()).or_default();
    if !kind.is_empty() {
        e.kind = kind.to_string();
    }
    if online.is_some() {
        e.online = online;
    }
    // "Crashes online, fine offline" → the problem is online-only from now on.
    let problem_online = n
        .notes
        .values()
        .any(|x| x.graphics_problem() && x.online == Some(true));
    let fine_offline = n
        .notes
        .values()
        .any(|x| x.kind == "fine" && x.online == Some(false));
    if problem_online && fine_offline {
        n.online_only = true;
    }
    write_json(&file(paths, app_id), &n)?;
    Ok(n)
}

/// What you saw in one start, in your words (empty removes it). Kept short.
pub fn set_said(paths: &Paths, app_id: &str, start: &str, said: &str) -> Result<()> {
    let mut n = load(paths, app_id);
    let said: String = said.trim().chars().take(500).collect();
    n.notes.entry(start.to_string()).or_default().said = said;
    write_json(&file(paths, app_id), &n)
}

/// Note a change you made yourself, now. It shows in History with the others, so starts after it
/// are read with it in mind.
pub fn add_my_change(paths: &Paths, app_id: &str, text: &str) -> Result<()> {
    let text: String = text.trim().chars().take(200).collect();
    if text.is_empty() {
        bail!("Write what you changed.");
    }
    let mut n = load(paths, app_id);
    n.my_changes.push(MyChange {
        at: key(crate::clock::now_local()),
        text,
    });
    write_json(&file(paths, app_id), &n)
}

/// Write down the game's own settings from now on (empty: not known any more).
pub fn set_in_game(paths: &Paths, app_id: &str, text: &str) -> Result<()> {
    let text: String = text.trim().chars().take(300).collect();
    let mut n = load(paths, app_id);
    if n.in_game.last().map_or("", |g| g.text.as_str()) == text {
        return Ok(());
    }
    let at = key(crate::clock::now_local());
    n.in_game.push(InGame { at, text });
    let extra = n.in_game.len().saturating_sub(50);
    n.in_game.drain(..extra);
    write_json(&file(paths, app_id), &n)
}

pub fn remove_my_change(paths: &Paths, app_id: &str, at: &str) -> Result<()> {
    let mut n = load(paths, app_id);
    n.my_changes.retain(|c| c.at != at);
    write_json(&file(paths, app_id), &n)
}

pub fn set_online_only(paths: &Paths, app_id: &str, on: bool) -> Result<()> {
    let mut n = load(paths, app_id);
    n.online_only = on;
    write_json(&file(paths, app_id), &n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_you_saw_and_your_own_changes_are_kept() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        set(&p, "1", "2026-12-06T08:34:42", "crash", None).unwrap();
        set_said(
            &p,
            "1",
            "2026-12-06T08:34:42",
            "  froze on match load, sound kept going ",
        )
        .unwrap();
        let n = load(&p, "1");
        let note = &n.notes["2026-12-06T08:34:42"];
        assert_eq!(note.kind, "crash");
        assert_eq!(note.said, "froze on match load, sound kept going");
        assert!(add_my_change(&p, "1", "   ").is_err());
        add_my_change(&p, "1", "Removed the high-res texture DLC").unwrap();
        let n = load(&p, "1");
        assert_eq!(n.my_changes.len(), 1);
        remove_my_change(&p, "1", &n.my_changes[0].at.clone()).unwrap();
        assert!(load(&p, "1").my_changes.is_empty());
    }

    #[test]
    fn in_game_settings_belong_to_the_starts_after_them() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        set_in_game(&p, "1", " async compute on ").unwrap();
        set_in_game(&p, "1", "async compute on").unwrap();
        assert_eq!(
            load(&p, "1").in_game.len(),
            1,
            "the same again adds nothing"
        );
        let n = RunNotes {
            in_game: vec![
                InGame {
                    at: "2026-12-27T09:00:00".into(),
                    text: "async compute on".into(),
                },
                InGame {
                    at: "2026-12-27T12:00:00".into(),
                    text: "async compute off".into(),
                },
            ],
            ..Default::default()
        };
        let at = |h| crate::clock::at(2026, 12, 27, h, 0, 0);
        assert_eq!(n.in_game_at(at(8)), None);
        assert_eq!(n.in_game_at(at(10)), Some("async compute on"));
        assert_eq!(n.in_game_at(at(13)), Some("async compute off"));
    }

    #[test]
    fn online_only_is_learned_from_answers() {
        let t = tempfile::tempdir().unwrap();
        let p = Paths::isolated(t.path());
        set(&p, "1240440", "2026-11-25T17:20:10", "fine", Some(false)).unwrap();
        assert!(!load(&p, "1240440").online_only);
        let n = set(&p, "1240440", "2026-11-25T19:20:06", "crash", Some(true)).unwrap();
        assert!(n.online_only);
        assert!(set(&p, "1240440", "x", "exploded", None).is_err());
    }
}
