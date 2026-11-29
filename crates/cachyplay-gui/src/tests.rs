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

/// Every text colour must reach 4.5:1 on every background it can sit on, in both themes
/// (House Standard). Colours come from ui/tokens.css, the only place they're defined.
#[test]
fn contrast_of_every_text_colour() {
    let css = include_str!("../ui/tokens.css");
    let block = |start: &str| -> std::collections::HashMap<String, String> {
        let from = css.find(start).expect(start) + start.len();
        let body = &css[from..from + css[from..].find('}').unwrap()];
        body.lines()
            .filter_map(|l| {
                let (k, v) = l.trim().split_once(':')?;
                let v = v.trim().trim_end_matches(';').trim();
                (k.starts_with("--") && v.starts_with('#'))
                    .then(|| (k.trim().to_string(), v[..7].to_string()))
            })
            .collect()
    };
    let lum = |hex: &str| {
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
    };
    let ratio = |a: &str, b: &str| {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    };
    let dark = block(":root {");
    let mut light = dark.clone();
    light.extend(block(":root[data-theme=\"light\"] {"));
    let texts = [
        "--text",
        "--muted",
        "--accent-default",
        "--success",
        "--warning",
        "--error",
    ];
    let backgrounds = ["--bg", "--sidebar", "--card", "--control", "--hover"];
    let mut failures = Vec::new();
    for (theme, t) in [("dark", &dark), ("light", &light)] {
        for fg in texts {
            for bg in backgrounds {
                let r = ratio(&t[fg], &t[bg]);
                if r < 4.5 {
                    failures.push(format!("{theme}: {fg} on {bg} is {r:.2}:1"));
                }
            }
        }
        // Filled accent buttons: dark ink in the dark theme, white in the light theme.
        let r = ratio(&t["--accent-ink-default"], &t["--accent-default"]);
        if r < 4.5 {
            failures.push(format!("{theme}: text on the accent is {r:.2}:1"));
        }
        let want_ink = if theme == "dark" {
            "#0C1016"
        } else {
            "#FFFFFF"
        };
        if t["--accent-ink-default"] != want_ink {
            failures.push(format!("{theme}: accent buttons must use {want_ink} ink"));
        }
        // The red Uninstall button: background-coloured text on the error colour.
        let r = ratio(&t["--bg"], &t["--error"]);
        if r < 4.5 {
            failures.push(format!("{theme}: text on the error colour is {r:.2}:1"));
        }
    }
    assert!(failures.is_empty(), "below 4.5:1:\n{}", failures.join("\n"));
}

/// index.html loads every script, in the order of SCRIPTS (main.js last, after what it uses).
#[test]
fn every_script_is_loaded_in_order() {
    let html = include_str!("../ui/index.html");
    let mut at = 0;
    for (name, _) in SCRIPTS {
        let tag = format!("<script src=\"{name}\"></script>");
        let found = html[at..]
            .find(&tag)
            .unwrap_or_else(|| panic!("{tag} missing or out of order"));
        at += found + tag.len();
    }
    assert!(WINDOW_FILES
        .iter()
        .all(|f| !f.starts_with("js/") || SCRIPTS.iter().any(|(n, _)| n == f)));
}

/// No colour is written anywhere but tokens.css.
#[test]
fn colours_live_only_in_the_tokens_file() {
    let hex = regex_lite_hex();
    let fixed = [
        ("style.css", include_str!("../ui/style.css")),
        ("index.html", include_str!("../ui/index.html")),
    ];
    for (name, text) in fixed.into_iter().chain(SCRIPTS) {
        let found: Vec<&str> = text
            .lines()
            .filter(|l| !l.contains("#FFFFFF\"]") && hex(l))
            .collect();
        assert!(
            found.is_empty(),
            "{name} has colours outside tokens.css: {found:?}"
        );
    }
}

/// The window's security rules (style-src 'self') ignore inline styles, so the page must not
/// rely on any: in beta.17 a `style="display:none"` was ignored and left an empty band.
#[test]
fn no_inline_styles() {
    let html = include_str!("../ui/index.html");
    assert!(
        !html.contains(" style="),
        "index.html has an inline style attribute"
    );
    assert!(!html.contains("<style"), "index.html has a <style> block");
    for (name, js) in SCRIPTS {
        assert!(
            !js.contains("setAttribute(\"style\""),
            "{name} sets a style attribute"
        );
        assert!(
            !js.contains(" style: "),
            "{name} passes a style attribute to h()"
        );
    }
}

/// A line with a #rgb/#rrggbb colour or rgb()/rgba() in it (ids like href="#x" don't count).
fn regex_lite_hex() -> impl Fn(&str) -> bool {
    |l: &str| {
        if l.contains("rgb(") || l.contains("rgba(") {
            return true;
        }
        let b = l.as_bytes();
        (0..b.len()).any(|i| {
            b[i] == b'#' && {
                let run = b[i + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .count();
                let next = b.get(i + 1 + run).copied().unwrap_or(b' ');
                matches!(run, 3 | 6 | 8)
                    && !next.is_ascii_alphanumeric()
                    && next != b'-'
                    && b[i + 1..i + 1 + run].iter().any(|c| c.is_ascii_digit())
            }
        })
    }
}

#[test]
fn cover_links_only_take_an_app_id() {
    for bad in ["", "/", "/../../etc/passwd", "/12a", "/%2e%2e"] {
        assert_eq!(cover_response(bad).status(), 404, "{bad}");
    }
}
