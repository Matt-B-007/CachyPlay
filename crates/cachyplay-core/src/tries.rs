// SPDX-License-Identifier: GPL-3.0-or-later
//! A permanent record of every change tried for a game: when it went on, when it came off, and why.
//! Undoing a fix used to erase it, so a fix that made things worse came back as "new". Now a fix
//! that crashed, black-screened or was undone because it made things worse stays ruled out for that
//! game (and only that game) until the player chooses "Try again".

use crate::clock::DateTime;
use crate::manage::{read_json, write_json};
use crate::paths::Paths;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Try {
    /// Fix id ("unity_d3d12"), "your_settings", "shader_cache" or "proton:<tool>".
    pub id: String,
    #[serde(default)]
    pub label: String,
    /// RFC 3339.
    pub on_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_at: Option<String>,
    /// "worse", "didnt_help", "testing" (the player's answer) or "auto" (CachyPlay saw it fail).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub off_reason: Option<String>,
    /// Ruled out for this game, in plain words ("Black screen: the game doesn't include Direct3D 12").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruled_out: Option<String>,
}

impl Try {
    fn time(s: &str) -> Option<DateTime> {
        crate::clock::wall(s)
    }
    pub fn on(&self) -> Option<DateTime> {
        Self::time(&self.on_at)
    }
    pub fn off(&self) -> Option<DateTime> {
        self.off_at.as_deref().and_then(Self::time)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Tries {
    #[serde(default)]
    pub tries: Vec<Try>,
}

impl Tries {
    /// Why this change is ruled out for this game, if it is (newest try decides).
    pub fn ruled_out(&self, id: &str) -> Option<&Try> {
        self.tries
            .iter()
            .rev()
            .find(|t| t.id == id)
            .filter(|t| t.ruled_out.is_some())
    }
    pub fn all_ruled_out(&self) -> Vec<&Try> {
        let mut seen: Vec<&str> = Vec::new();
        let mut out = Vec::new();
        for t in self.tries.iter().rev() {
            if seen.contains(&t.id.as_str()) {
                continue;
            }
            seen.push(&t.id);
            if t.ruled_out.is_some() {
                out.push(t);
            }
        }
        out
    }
}

fn file(paths: &Paths, app_id: &str) -> PathBuf {
    paths.data.join("tries").join(format!("{app_id}.json"))
}

/// What the player's own answer means, in words. It always wins over what CachyPlay noted.
fn answer_words(reason: &str) -> Option<&'static str> {
    match reason {
        "worse" => Some("You undid it because it made things worse."),
        "didnt_help" => Some("You undid it because it didn't help."),
        _ => None,
    }
}

pub fn load(paths: &Paths, app_id: &str) -> Tries {
    let mut t: Tries = read_json(&file(paths, app_id)).unwrap_or_default();
    for x in &mut t.tries {
        if let Some(l) = crate::fixes::plain_label(&x.id) {
            x.label = l.into();
        }
        // Older versions could keep CachyPlay's note over the player's answer. (A cleared mark,
        // after "Try again", stays cleared.)
        if let (Some(_), Some(w)) = (&x.ruled_out, x.off_reason.as_deref().and_then(answer_words)) {
            x.ruled_out = Some(w.into());
        }
    }
    t
}

fn save(paths: &Paths, app_id: &str, t: &Tries) -> Result<()> {
    write_json(&file(paths, app_id), t)
}

/// A change went on. Trying something again starts a new, not-ruled-out try.
pub fn record_on(paths: &Paths, app_id: &str, id: &str, label: &str) -> Result<()> {
    record_on_at(paths, app_id, id, label, &crate::clock::now_rfc3339())
}

/// The same, with the time it went on (a fix's own `applied_at`). An empty or unreadable time
/// means now.
pub fn record_on_at(paths: &Paths, app_id: &str, id: &str, label: &str, at: &str) -> Result<()> {
    let at = if crate::clock::wall(at).is_some() {
        at.to_string()
    } else {
        crate::clock::now_rfc3339()
    };
    let mut t = load(paths, app_id);
    if t.tries.iter().any(|x| x.id == id && x.off_at.is_none()) {
        return Ok(());
    }
    t.tries.push(Try {
        id: id.into(),
        label: label.into(),
        on_at: at,
        off_at: None,
        off_reason: None,
        ruled_out: None,
    });
    save(paths, app_id, &t)
}

/// A change came off. "worse" and "didnt_help" rule it out for this game.
pub fn record_off(paths: &Paths, app_id: &str, id: &str, reason: Option<&str>) -> Result<()> {
    record_off_after(paths, app_id, id, reason, &[])
}

/// The same, knowing when the game's GPU crashes were: a change that was on when the game crashed
/// stays ruled out whatever the reason given ("Just testing" included), so undoing it doesn't make
/// it come back as new.
pub fn record_off_after(
    paths: &Paths,
    app_id: &str,
    id: &str,
    reason: Option<&str>,
    crashes: &[DateTime],
) -> Result<()> {
    let mut t = load(paths, app_id);
    if let Some(x) = t
        .tries
        .iter_mut()
        .rev()
        .find(|x| x.id == id && x.off_at.is_none())
    {
        x.off_at = Some(crate::clock::now_rfc3339());
        x.off_reason = reason.map(str::to_string);
        let crashed = x
            .on()
            .and_then(|on| crashes.iter().filter(|c| **c > on).min().copied());
        if let Some(w) = reason.and_then(answer_words) {
            x.ruled_out = Some(w.into());
        } else if x.ruled_out.is_none() {
            x.ruled_out = crashed.map(|c| {
                format!(
                    "The game crashed with it on ({}), so it didn't help.",
                    c.strftime("%b %-d, %H:%M")
                )
            });
        }
        save(paths, app_id, &t)?;
    }
    Ok(())
}

/// CachyPlay saw a change fail (a crash with it on, or the game's log showing it can't work).
pub fn rule_out(paths: &Paths, app_id: &str, id: &str, label: &str, why: &str) -> Result<()> {
    let mut t = load(paths, app_id);
    match t.tries.iter_mut().rev().find(|x| x.id == id) {
        Some(x) if x.ruled_out.as_deref() == Some(why) => return Ok(()),
        Some(x) => x.ruled_out = Some(why.into()),
        None => t.tries.push(Try {
            id: id.into(),
            label: label.into(),
            on_at: crate::clock::now_rfc3339(),
            off_at: None,
            off_reason: Some("auto".into()),
            ruled_out: Some(why.into()),
        }),
    }
    save(paths, app_id, &t)
}

/// "Try again": clear the ruled-out mark so the suggestion is offered once more.
pub fn try_again(paths: &Paths, app_id: &str, id: &str) -> Result<()> {
    let mut t = load(paths, app_id);
    for x in t.tries.iter_mut().filter(|x| x.id == id) {
        x.ruled_out = None;
    }
    save(paths, app_id, &t)
}

#[cfg(test)]
mod crash_tests {
    use super::*;

    #[test]
    fn a_change_that_was_on_for_a_crash_stays_ruled_out_after_just_testing() {
        let dir = tempfile::tempdir().unwrap();
        let p = Paths::isolated(dir.path());
        record_on(&p, "1", "shader_cache", "Fresh shader cache").unwrap();
        let on = load(&p, "1").tries[0].on().unwrap();
        let crash = on + crate::clock::mins(8);
        record_off_after(&p, "1", "shader_cache", Some("testing"), &[crash]).unwrap();
        let why = load(&p, "1")
            .ruled_out("shader_cache")
            .and_then(|t| t.ruled_out.clone())
            .expect("ruled out");
        assert!(why.contains("crashed with it on"), "{why}");
        // A crash from before it went on doesn't count.
        record_on(&p, "1", "unity_d3d12", "Direct3D 12").unwrap();
        let before = on - crate::clock::mins(30);
        record_off_after(&p, "1", "unity_d3d12", Some("testing"), &[before]).unwrap();
        assert!(load(&p, "1").ruled_out("unity_d3d12").is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fix put on before its going-on was recorded still leaves a line when it comes off, and
    /// the player's own answer replaces a note CachyPlay saved earlier.
    #[test]
    fn every_removal_is_recorded_and_the_players_answer_wins() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::isolated(tmp.path());
        crate::manage::write_json(
            &p.data.join("fixes").join("9.json"),
            &serde_json::json!({"app_id":"9","fixes":[{"id":"shader_cache","label":"Fresh shader cache","env":{},"args":[],"applied_at":"2026-11-25T21:31:04-08:00"}]}),
        )
        .unwrap();
        assert!(load(&p, "9").tries.is_empty(), "no record of it going on");
        crate::fixes::remove(&p, "9", "shader_cache").unwrap();
        let t = load(&p, "9");
        assert_eq!(t.tries.len(), 1, "{:?}", t.tries);
        assert_eq!(t.tries[0].on_at, "2026-11-25T21:31:04-08:00");
        assert!(t.tries[0].off().is_some());
        // CachyPlay noted a reason, then the player said it made things worse.
        record_on(&p, "9", "nvidia_raw_access_chains", "x").unwrap();
        rule_out(
            &p,
            "9",
            "nvidia_raw_access_chains",
            "x",
            "This crash is an NVIDIA Xid 109 hang.",
        )
        .unwrap();
        record_off(&p, "9", "nvidia_raw_access_chains", Some("worse")).unwrap();
        let why = load(&p, "9")
            .ruled_out("nvidia_raw_access_chains")
            .unwrap()
            .ruled_out
            .clone()
            .unwrap();
        assert!(why.contains("made things worse"), "{why}");
    }

    #[test]
    fn undone_fixes_stay_ruled_out_until_tried_again() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Paths::isolated(tmp.path());
        record_on(&p, "5472080", "unity_d3d12", "Start in Direct3D 12").unwrap();
        record_on(&p, "5472080", "unity_d3d12", "Start in Direct3D 12").unwrap();
        assert_eq!(load(&p, "5472080").tries.len(), 1, "no duplicate while on");
        record_off(&p, "5472080", "unity_d3d12", Some("worse")).unwrap();
        let t = load(&p, "5472080");
        assert!(t
            .ruled_out("unity_d3d12")
            .unwrap()
            .ruled_out
            .as_deref()
            .unwrap()
            .contains("made things worse"));
        assert!(t.tries[0].off().is_some());
        // "Just testing" doesn't rule anything out.
        record_on(&p, "5472080", "shader_cache", "Fresh shader cache").unwrap();
        record_off(&p, "5472080", "shader_cache", Some("testing")).unwrap();
        assert!(load(&p, "5472080").ruled_out("shader_cache").is_none());
        // Other games aren't affected.
        assert!(load(&p, "1240440").ruled_out("unity_d3d12").is_none());
        try_again(&p, "5472080", "unity_d3d12").unwrap();
        assert!(load(&p, "5472080").ruled_out("unity_d3d12").is_none());
        rule_out(
            &p,
            "5472080",
            "unity_d3d12",
            "Start in Direct3D 12",
            "Black screen",
        )
        .unwrap();
        assert_eq!(load(&p, "5472080").all_ruled_out().len(), 1);
    }
}
