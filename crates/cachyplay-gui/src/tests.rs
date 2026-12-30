// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn watcher_slows_down_when_unfocused_or_hidden() {
    assert_eq!(watch_interval(true, true, false), Duration::from_secs(3));
    assert_eq!(watch_interval(true, false, false), Duration::from_secs(10));
    // Hidden: no window updates, only a light look for the tray or notifications.
    assert_eq!(watch_interval(false, false, false), Duration::from_secs(10));
    // Changes waiting for Steam to close still run promptly.
    assert_eq!(watch_interval(false, false, true), Duration::from_secs(5));
}

const COLORS: &str = include_str!("../qml/Colors.qml");

/// The dark and light value of one of CachyPlay's own colours in Colors.qml
/// (`name: dark ? "#…" : "#…"`).
fn own_colour(name: &str) -> (String, String) {
    let line = COLORS
        .lines()
        .find(|l| l.contains(&format!("property color {name}:")))
        .unwrap_or_else(|| panic!("{name} in Colors.qml"));
    let hex: Vec<String> = line
        .split('"')
        .filter(|p| p.starts_with('#'))
        .map(|p| p.to_string())
        .collect();
    assert_eq!(
        hex.len(),
        2,
        "{name} should have a dark and a light value: {line}"
    );
    (hex[0].clone(), hex[1].clone())
}

/// A colour as the window shows it in Breeze Dark or Light: CachyPlay's own value from Colors.qml,
/// or Breeze's where Colors.qml takes Plasma's (the part after `dark ?` that isn't a "#…").
fn shown_colour(name: &str, dark: bool) -> String {
    let line = COLORS
        .lines()
        .find(|l| l.contains(&format!("property color {name}:")))
        .unwrap_or_else(|| panic!("{name} in Colors.qml"));
    let hex: Vec<&str> = line.split('"').filter(|p| p.starts_with('#')).collect();
    // Breeze's own values for the theme colours Colors.qml can take.
    let breeze = |what: &str| -> &'static str {
        match (what, dark) {
            ("positiveTextColor", true) => "#27AE60",
            ("positiveTextColor", false) => "#27AE60",
            ("negativeTextColor", true) => "#DA4453",
            ("negativeTextColor", false) => "#DA4453",
            ("linkColor", true) => "#1D99F3",
            ("linkColor", false) => "#2980B9",
            ("textColor", true) => "#FCFCFC",
            ("textColor", false) => "#232629",
            _ => panic!("no Breeze value for {what}"),
        }
    };
    let theme_part = |l: &str| -> Option<&'static str> {
        [
            "positiveTextColor",
            "negativeTextColor",
            "linkColor",
            "textColor",
        ]
        .into_iter()
        .find(|w| l.contains(w))
        .map(breeze)
    };
    match hex.len() {
        2 => (if dark { hex[0] } else { hex[1] }).to_string(),
        1 => {
            // "dark ? Kirigami.Theme.x : "#…"" or "dark ? "#…" : Kirigami.Theme.x"
            let (before, _) = line.split_once(hex[0]).unwrap();
            let hex_is_dark = before.trim_end().ends_with('?');
            if dark == hex_is_dark {
                hex[0].to_string()
            } else {
                theme_part(line).unwrap().to_string()
            }
        }
        _ => theme_part(line)
            .unwrap_or_else(|| panic!("{name}: can't tell its colour"))
            .to_string(),
    }
}

fn blend(fg: &str, bg: &str, alpha: f64) -> String {
    let ch = |h: &str, i: usize| u8::from_str_radix(&h[1 + 2 * i..3 + 2 * i], 16).unwrap() as f64;
    format!(
        "#{:02X}{:02X}{:02X}",
        (alpha * ch(fg, 0) + (1.0 - alpha) * ch(bg, 0)).round() as u8,
        (alpha * ch(fg, 1) + (1.0 - alpha) * ch(bg, 1)).round() as u8,
        (alpha * ch(fg, 2) + (1.0 - alpha) * ch(bg, 2)).round() as u8
    )
}

/// Every colour used for text, on every Breeze background a card or the window has, in both
/// themes; and the ink on every filled button. At least 4.5:1 (small text).
#[test]
fn contrast_of_every_text_colour() {
    let backgrounds = [
        (true, ["#202326", "#141618", "#26292D"]),
        (false, ["#EFF0F1", "#FFFFFF", "#FDFEFF"]),
    ];
    let strength: f64 = COLORS
        .lines()
        .find_map(|l| {
            l.split_once("property real mutedStrength:")
                .map(|(_, v)| v.trim().parse().unwrap())
        })
        .expect("mutedStrength in Colors.qml");
    let mut failures = Vec::new();
    for (dark, bgs) in backgrounds {
        let theme = if dark { "dark" } else { "light" };
        for bg in bgs {
            let text = shown_colour("text", dark);
            let mut all: Vec<(&str, String)> = ["text", "accent", "good", "warn", "bad", "info"]
                .iter()
                .map(|n| (*n, shown_colour(n, dark)))
                .collect();
            all.push(("muted", blend(&text, bg, strength)));
            for (name, fg) in all {
                let r = ratio(&fg, bg);
                if r < 4.5 {
                    failures.push(format!("{theme}: {name} {fg} on {bg} is {r:.2}:1"));
                }
            }
        }
        for (ink, fill) in [("accentInk", "accent"), ("onDanger", "bad")] {
            let (i, f) = (shown_colour(ink, dark), shown_colour(fill, dark));
            let r = ratio(&i, &f);
            if r < 4.5 {
                failures.push(format!("{theme}: {ink} {i} on {fill} {f} is {r:.2}:1"));
            }
        }
    }
    assert!(failures.is_empty(), "below 4.5:1:\n{}", failures.join("\n"));
}

fn luminance(hex: &str) -> f64 {
    let c: Vec<f64> = (0..3)
        .map(|i| u8::from_str_radix(&hex[1 + 2 * i..3 + 2 * i], 16).unwrap() as f64 / 255.0)
        .map(|v| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn ratio(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// CachyPlay's own colours (the orange accent and the amber warning) reach 4.5:1 on Breeze's
/// window, view and card backgrounds in both themes, and so does the ink on accent buttons
/// (House Standard). Everything else comes from Plasma's colour scheme.
#[test]
fn contrast_of_cachyplays_own_colours() {
    // Breeze Dark and Breeze Light: window, view, and a card (the window lightened a little).
    let backgrounds = [
        ("dark", ["#202326", "#141618", "#26292D"]),
        ("light", ["#EFF0F1", "#FFFFFF", "#FDFEFF"]),
    ];
    let (accent_d, accent_l) = own_colour("accent");
    let (ink_d, ink_l) = own_colour("accentInk");
    let (warn_d, warn_l) = own_colour("warn");
    let mut failures = Vec::new();
    for (theme, bgs) in backgrounds {
        let (accent, ink, warn) = if theme == "dark" {
            (&accent_d, &ink_d, &warn_d)
        } else {
            (&accent_l, &ink_l, &warn_l)
        };
        for bg in bgs {
            for (name, fg) in [("accent", accent), ("warn", warn)] {
                let r = ratio(fg, bg);
                if r < 4.5 {
                    failures.push(format!("{theme}: {name} {fg} on {bg} is {r:.2}:1"));
                }
            }
        }
        let r = ratio(ink, accent);
        if r < 4.5 {
            failures.push(format!("{theme}: text on the accent is {r:.2}:1"));
        }
    }
    assert_eq!(ink_d, "#0C1016", "dark accent buttons use dark ink");
    assert_eq!(ink_l, "#FFFFFF", "light accent buttons use white ink");
    // A warning never reads as the accent: the amber is clearly apart from the orange.
    assert_ne!(warn_d, accent_d);
    assert!(failures.is_empty(), "below 4.5:1:\n{}", failures.join("\n"));
}

/// The renders were made with the accent Colors.qml has now: change the colour and the images must
/// be rendered again (`sh assets/renders/render.sh`), or they'd show the old orange.
#[test]
fn renders_match_the_accent_colour() {
    let made: serde_json::Value =
        serde_json::from_str(include_str!("../../../assets/renders/out/renders.json")).unwrap();
    let (dark, light) = own_colour("accent");
    for (theme, want) in [("dark", dark), ("light", light)] {
        let got = made[format!("accent_{theme}")].as_str().unwrap_or_default();
        assert!(
            got.eq_ignore_ascii_case(&want),
            "the {theme} renders were made with {got}, but Colors.qml's accent is {want}: run sh assets/renders/render.sh"
        );
    }
}

/// A line with a #rgb/#rrggbb colour, a Qt.rgba/hsla/hsva made from numbers, or a named colour
/// ("white") in it. "transparent" is fine.
fn hard_coded_colour(l: &str) -> bool {
    let b = l.as_bytes();
    let hex = (0..b.len()).any(|i| {
        b[i] == b'#' && {
            let run = b[i + 1..]
                .iter()
                .take_while(|c| c.is_ascii_hexdigit())
                .count();
            matches!(run, 3 | 6 | 8)
                && b.get(i + 1 + run)
                    .is_none_or(|c| !c.is_ascii_alphanumeric())
        }
    });
    let numbers = ["Qt.rgba(", "Qt.hsla(", "Qt.hsva("].iter().any(|f| {
        l.split(f)
            .skip(1)
            .any(|rest| rest.trim_start().starts_with(|c: char| c.is_ascii_digit()))
    });
    let named = [
        "\"white\"",
        "\"black\"",
        "\"red\"",
        "\"green\"",
        "\"orange\"",
        "\"grey\"",
        "\"gray\"",
        "\"yellow\"",
        "\"blue\"",
    ]
    .iter()
    .any(|n| l.contains(n) && (l.contains("color") || l.contains("Color")));
    hex || numbers || named
}

fn qml_files() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("qml");
    let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "qml"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

/// Colours are written only in Colors.qml; every other file uses Colors.* (House Standard).
#[test]
fn colours_live_only_in_the_colours_file() {
    let mut found = Vec::new();
    for (name, text) in qml_files() {
        if name == "Colors.qml" {
            continue;
        }
        for (n, l) in text.lines().enumerate() {
            if !l.trim_start().starts_with("//") && hard_coded_colour(l) {
                found.push(format!("{name}:{}: {}", n + 1, l.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "colours outside Colors.qml:\n{}",
        found.join("\n")
    );
    assert!(hard_coded_colour("color: \"#FF7A45\""));
    assert!(hard_coded_colour("color: Qt.rgba(0, 0, 0, 0.5)"));
    assert!(!hard_coded_colour(
        "color: Qt.rgba(Colors.text.r, Colors.text.g, Colors.text.b, 0.1)"
    ));
    assert!(!hard_coded_colour("color: \"transparent\""));
}

/// Every window file has its licence line and imports the module (a file that doesn't would
/// see the shared App, Colors and Words as plain types, not the one shared copy).
#[test]
fn every_window_file_is_built_in_and_well_formed() {
    let files = qml_files();
    assert!(files.len() > 20);
    for (name, text) in &files {
        assert!(
            text.starts_with("// SPDX-License-Identifier: GPL-3.0-or-later"),
            "{name}"
        );
        assert!(
            text.contains("\nimport CachyPlay\n"),
            "{name} must import CachyPlay"
        );
        assert!(
            WINDOW_FILES.contains(&name.as_str()),
            "{name} isn't built in"
        );
    }
    assert!(WINDOW_FILES.contains(&"Main.qml"));
}

/// Every member used on the shared objects (App.x, Facts.x, Notices.x, Words.x, Colors.x, Pad.x)
/// exists. QML only finds a missing one when that line runs, so a function moved or renamed
/// without updating every caller would otherwise reach people as a broken button.
#[test]
fn every_shared_member_used_exists() {
    let files = qml_files();
    let text_of = |n: &str| {
        files
            .iter()
            .find(|(f, _)| f == &format!("{n}.qml"))
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| panic!("{n}.qml"))
    };
    let ident = |s: &str| {
        s.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect::<String>()
    };
    let mut missing = Vec::new();
    for shared in ["App", "Facts", "Notices", "Words", "Colors", "Pad"] {
        let own = text_of(shared);
        let members: std::collections::HashSet<String> = own
            .lines()
            .filter_map(|l| {
                let l = l.trim_start();
                let l = l.strip_prefix("readonly ").unwrap_or(l);
                let l = l.strip_prefix("default ").unwrap_or(l);
                if let Some(rest) = l.strip_prefix("property ") {
                    rest.split_whitespace().nth(1).map(ident)
                } else if let Some(rest) = l.strip_prefix("function ") {
                    Some(ident(rest))
                } else {
                    l.strip_prefix("signal ").map(ident)
                }
            })
            .collect();
        for (file, text) in &files {
            for (at, _) in text.match_indices(&format!("{shared}.")) {
                // A whole word ("App." not "myApp."), and not a file name in text ("App.qml").
                if text[..at]
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                {
                    continue;
                }
                let m = ident(&text[at + shared.len() + 1..]);
                if !m.is_empty() && m != "qml" && !members.contains(&m) {
                    missing.push(format!("{file}: {shared}.{m}"));
                }
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(missing.is_empty(), "used but not defined: {missing:?}");
}

/// Every command the window calls exists (a typo would only show up as an error at runtime).
#[test]
fn every_command_the_window_calls_exists() {
    let mut missing = Vec::new();
    for (name, text) in qml_files() {
        for pat in ["call(\"", "now(\""] {
            for rest in text.split(pat).skip(1) {
                let cmd = &rest[..rest.find('"').unwrap()];
                if !dispatch::NAMES.contains(&cmd) {
                    missing.push(format!("{name}: {cmd}"));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "unknown commands:\n{}",
        missing.join("\n")
    );
    let mut names = dispatch::NAMES.to_vec();
    names.sort();
    names.dedup();
    assert_eq!(
        names.len(),
        dispatch::NAMES.len(),
        "a command is listed twice"
    );
}

#[test]
fn commands_check_their_arguments() {
    let e = dispatch::invoke("no_such_command", &serde_json::Value::Null).unwrap_err();
    assert!(e.contains("unknown command"), "{e}");
    let e = dispatch::invoke(
        "set_enabled",
        &serde_json::json!({ "app_id": "1", "enabled": "yes" }),
    )
    .unwrap_err();
    assert!(e.starts_with("enabled:"), "{e}");
    // A plain command with no arguments.
    assert!(dispatch::invoke("whats_new", &serde_json::Value::Null)
        .unwrap()
        .is_string());
}

#[test]
fn cover_pictures_only_for_an_app_id() {
    for bad in ["", "/", "../../etc/passwd", "12a", "%2e%2e", "heroic-x"] {
        assert_eq!(cover_file(bad.into()).unwrap(), None, "{bad}");
    }
}

#[test]
fn controller_buttons_and_sticks() {
    use evdev::{AbsoluteAxisCode as Abs, KeyCode as Key};
    assert_eq!(pad::button_name(Key::BTN_SOUTH), Some("a"));
    assert_eq!(pad::button_name(Key::BTN_START), Some("start"));
    assert_eq!(pad::button_name(Key::KEY_A), None);
    assert_eq!(
        pad::axis_buttons(Abs::ABS_X, -0.9),
        vec![("left", true), ("right", false)]
    );
    // A small push off centre doesn't count.
    assert_eq!(
        pad::axis_buttons(Abs::ABS_Y, 0.2),
        vec![("up", false), ("down", false)]
    );
    assert_eq!(
        pad::axis_buttons(Abs::ABS_HAT0Y, 1.0),
        vec![("up", false), ("down", true)]
    );
    assert_eq!(pad::axis_buttons(Abs::ABS_RZ, 0.9), vec![("rt", true)]);
    assert!(pad::axis_buttons(Abs::ABS_MISC, 1.0).is_empty());
}

/// "How did it end?" never opens over a game, waits for the game's programs to close, and gives up
/// when that takes too long.
#[test]
fn the_question_waits_and_never_opens_over_a_game() {
    let s = Duration::from_secs;
    assert_eq!(may_ask(true, false, s(5)), Asking::Never);
    assert_eq!(may_ask(true, true, s(1)), Asking::Never);
    assert_eq!(may_ask(false, true, s(30)), Asking::Wait);
    assert_eq!(may_ask(false, false, s(1)), Asking::Wait);
    assert_eq!(may_ask(false, false, s(5)), Asking::Now);
    assert_eq!(may_ask(false, true, s(200)), Asking::Never);
}

/// The question's answers save the same things as always: every kind of answer the core knows is
/// in one of its steps, and nothing else.
#[test]
fn the_question_offers_every_answer_there_is() {
    let files = qml_files();
    let text = |n: &str| files.iter().find(|(f, _)| f == n).unwrap().1.clone();
    let words = text("Words.qml");
    let line = words
        .split("noteChoices: ")
        .nth(1)
        .and_then(|r| r.split("]]").next())
        .unwrap();
    let kinds: Vec<&str> = line
        .split("[\"")
        .skip(1)
        .filter_map(|x| x.split('"').next())
        .collect();
    assert_eq!(kinds.len(), 8, "{kinds:?}");
    let q = text("EndQuestion.qml");
    for k in kinds {
        assert!(q.contains(&format!("\"{k}\"")), "{k} can't be answered");
    }
}
