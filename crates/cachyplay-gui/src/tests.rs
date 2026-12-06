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
