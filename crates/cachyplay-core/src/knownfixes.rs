// SPDX-License-Identifier: GPL-3.0-or-later
//! What other players found for a game, shipped with CachyPlay: a short list with report counts and
//! dates, counted from ProtonDB's public reports by `scripts/known-fixes.py`. Nothing is
//! downloaded and nothing is sent. This PC's own results always count for more.

use crate::clock::DateTime;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Known {
    /// "proton" (a Proton ran better), "setting" (a launch setting) or "tip" (something to do).
    pub kind: String,
    /// The setting, "NAME=value".
    #[serde(default)]
    pub set: String,
    /// The Proton, by Steam's internal name ("proton_10").
    #[serde(default)]
    pub tool: String,
    /// How many reports.
    pub n: usize,
    /// "nvidia" when every one of those reports came from an NVIDIA card, else "".
    #[serde(default)]
    pub gpu: String,
    /// The first and the newest of those reports (2026-07-20).
    pub first: String,
    pub last: String,
    /// These reports say newer Protons are worse for this game.
    #[serde(default)]
    pub newer_worse: bool,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    /// Reports about the game in the year counted.
    pub reports: usize,
    pub known: Vec<Known>,
}

#[derive(Debug, Deserialize)]
struct File {
    newest_report: String,
    games: HashMap<String, Game>,
}

fn file() -> &'static File {
    static FILE: OnceLock<File> = OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../data/known-fixes.json"))
            .expect("known-fixes.json is checked by a test")
    })
}

/// The date of the newest report counted.
pub fn read_up_to() -> &'static str {
    &file().newest_report
}

/// What's known for a game, leaving out what's only from NVIDIA cards on another card.
pub fn for_game(app_id: &str, nvidia: bool) -> Vec<Known> {
    file()
        .games
        .get(app_id)
        .map(|g| {
            g.known
                .iter()
                .filter(|k| nvidia || k.gpu != "nvidia")
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// "Jul 20, 2026" from "2026-07-20" (as it is when it can't be read).
pub fn day(date: &str) -> String {
    crate::clock::parse(&format!("{date} 00:00"), "%Y-%m-%d %H:%M")
        .map(|d| d.strftime("%b %-d, %Y").to_string())
        .unwrap_or_else(|| date.to_string())
}

impl Known {
    /// "4 reports from NVIDIA players, Jun 23, 2026 to Sep 14, 2026"
    pub fn counted(&self) -> String {
        let who = if self.gpu == "nvidia" {
            " from NVIDIA players"
        } else {
            ""
        };
        let when = if self.first == self.last {
            day(&self.last)
        } else {
            format!("{} to {}", day(&self.first), day(&self.last))
        };
        format!(
            "{} report{}{who}, {when}",
            self.n,
            if self.n == 1 { "" } else { "s" }
        )
    }

    /// The setting's name and value.
    pub fn pair(&self) -> Option<(&str, &str)> {
        self.set.split_once('=')
    }

    /// The fix's id: the same setting always has the same one.
    pub fn id(&self) -> String {
        if self.set == crate::fixes::NVIDIA_GENERATED_COMMANDS_SETTING {
            return crate::fixes::NVIDIA_GENERATED_COMMANDS.into();
        }
        let tidy: String = self
            .set
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        format!("players_{tidy}")
    }

    /// What the thing is, in a few words, for lists.
    pub fn title(&self) -> String {
        match self.kind.as_str() {
            "proton" => format!("Use Valve's {}", crate::compat::friendly(&self.tool)),
            "setting" => what_it_does(&self.set).map_or_else(
                || format!("Set {}", self.set),
                |w| format!("{w} ({})", self.set),
            ),
            _ => self.text.clone(),
        }
    }
}

/// What a setting does, in plain words.
pub fn what_it_does(set: &str) -> Option<&'static str> {
    let (name, value) = set.split_once('=')?;
    Some(match name {
        "PROTON_USE_WINED3D" => "Draw through WineD3D instead of DXVK (slower, sometimes steadier)",
        "PROTON_NO_ESYNC" | "PROTON_NO_FSYNC" | "PROTON_NO_NTSYNC" => {
            "Turn off one of Proton's speed-ups for games' timing"
        }
        "PROTON_FORCE_LARGE_ADDRESS_AWARE" if value == "1" => {
            "Let an older 32-bit game use more memory"
        }
        "PROTON_FORCE_LARGE_ADDRESS_AWARE" => "Keep an older 32-bit game to its original memory",
        "PROTON_NO_D3D12" => "Hide Direct3D 12, so the game uses an older one",
        "PROTON_NO_D3D11" => "Hide Direct3D 11, so the game uses an older one",
        "PROTON_HEAP_DELAY_FREE" => "Keep freed memory a little longer (hides some game bugs)",
        "PROTON_OLD_GL_STRING" => "Shorten the driver's feature list for old OpenGL games",
        "PROTON_HIDE_NVIDIA_GPU" => "Hide from the game that the card is NVIDIA",
        "PROTON_DISABLE_NVAPI" => "Turn off NVIDIA's extras (DLSS, Reflex) for the game",
        "PROTON_USE_WOW64" => "Run a 32-bit game in Wine's newer 64-bit mode",
        "PROTON_SET_GAME_DRIVE" => "Give the game its own drive letter",
        "PROTON_MEDIA_USE_GST" => "Play the game's videos another way",
        "SDL_VIDEODRIVER" => "Use X11 instead of Wayland",
        "VKD3D_DISABLE_EXTENSIONS" => "Turn off graphics features for Direct3D 12",
        "VKD3D_CONFIG" => "Change how Direct3D 12 is translated",
        "VKD3D_FEATURE_LEVEL" => "Tell the game which Direct3D 12 level the card has",
        "DXVK_CONFIG" => "Change how Direct3D 11 is translated",
        "STAGING_SHARED_MEMORY" => "Use shared memory between Wine's parts",
        _ => return None,
    })
}

/// Where something known stands on this PC: "worked here", "ruled out here", "in use", "tried" or
/// "not tried". The game's own results count more than anyone's reports.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shown {
    pub title: String,
    pub text: String,
    pub counted: String,
    pub state: &'static str,
}

/// "Checked Dec 27, 2026." with a warning once it's four months old.
pub fn checked_line(on: DateTime, now: DateTime) -> String {
    let mut s = format!("Checked {}.", on.strftime("%b %-d, %Y"));
    let days = crate::clock::between(on, now).as_secs() / 86_400;
    if days > 120 {
        s.push_str(&format!(
            " That's {} months ago: newer drivers may have changed this.",
            days / 30
        ));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_short_dated_and_only_sets_what_fixes_may_set() {
        let f = file();
        assert!(include_str!("../data/known-fixes.json").len() < 100_000);
        assert!(f.games.contains_key("1240440"));
        for (id, g) in &f.games {
            assert!(id.bytes().all(|b| b.is_ascii_digit()));
            for k in &g.known {
                assert!(["proton", "setting", "tip"].contains(&k.kind.as_str()));
                assert!(k.n > 0 && k.first <= k.last && day(&k.last) != k.last);
                assert_eq!(k.kind == "setting", !k.set.is_empty(), "{id}");
                if k.kind == "setting" {
                    let (name, _) = k.pair().unwrap();
                    assert!(crate::fixes::fix_env_allowed(name), "{name}");
                    assert!(what_it_does(&k.set).is_some(), "{name}");
                }
                if k.kind != "setting" {
                    assert!(!k.text.is_empty());
                }
            }
        }
    }

    #[test]
    fn nvidia_reports_are_only_for_nvidia_cards() {
        assert!(for_game("1240440", true).iter().any(|k| k.newer_worse));
        assert!(for_game("1240440", false).is_empty());
        assert!(for_game("1", true).is_empty());
    }

    #[test]
    fn old_advice_says_so() {
        let at = |m, d| crate::clock::at(2027, m, d, 0, 0, 0);
        let on = crate::clock::at(2026, 12, 27, 0, 0, 0);
        assert_eq!(checked_line(on, at(1, 5)), "Checked Dec 27, 2026.");
        assert!(checked_line(on, at(8, 5)).contains("7 months ago"));
    }
}
