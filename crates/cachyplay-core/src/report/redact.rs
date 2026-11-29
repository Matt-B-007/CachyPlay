// SPDX-License-Identifier: GPL-3.0-or-later
//! Taking personal details out of bug reports: user names, Steam IDs, keys and tokens.

use super::*;

/// Removes personal details from everything written into the report.
pub struct Redactor {
    pub(super) pairs: Vec<(String, String)>,
}

impl Redactor {
    pub fn new(paths: &Paths, ctx: Option<&Ctx>) -> Redactor {
        let mut pairs = Vec::new();
        let home = paths.home.to_string_lossy().into_owned();
        if home.len() > 1 {
            pairs.push((home.clone(), "~".to_string()));
            // Windows-style paths inside Proton logs: Z:\home\you (with or without the drive)
            pairs.push((format!("Z:{}", home.replace('/', "\\")), "~".to_string()));
            pairs.push((format!("z:{}", home.replace('/', "\\")), "~".to_string()));
            pairs.push((home.replace('/', "\\"), "~".to_string()));
        }
        if let Some(user) = std::env::var("USER").ok().filter(|u| u.len() > 2) {
            pairs.push((user, "<user>".into()));
        }
        if let Some(host) = fs::read_to_string("/etc/hostname")
            .ok()
            .map(|h| h.trim().to_string())
            .filter(|h| h.len() > 2)
        {
            pairs.push((host, "<host>".into()));
        }
        if let Some(ctx) = ctx {
            if ctx.account.account_id.len() > 3 {
                pairs.push((ctx.account.account_id.clone(), "<account>".into()));
            }
            if ctx.account.persona.len() > 2 {
                pairs.push((ctx.account.persona.clone(), "<persona>".into()));
            }
        }
        pairs.sort_by_key(|(a, _)| std::cmp::Reverse(a.len()));
        Redactor { pairs }
    }

    pub fn apply(&self, text: &str) -> String {
        let mut out = text.to_string();
        for (from, to) in &self.pairs {
            out = out.replace(from, to);
        }
        let out = redact_patterns(&redact_steamid64(&out));
        out.lines()
            .map(redact_secret_line)
            .collect::<Vec<_>>()
            .join("\n")
            + if text.ends_with('\n') { "\n" } else { "" }
    }
}

/// Network and hardware identifiers: MAC addresses, IP addresses, NVIDIA GPU UUIDs.
pub fn redact_patterns(text: &str) -> String {
    use regex::Regex;
    use std::sync::OnceLock;
    static PATS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let pats = PATS.get_or_init(|| {
        let octet = r"(?:25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)";
        vec![
            (Regex::new(r"GPU-[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}").unwrap(), "GPU-<id>"),
            (Regex::new(r"\b(?:[0-9a-fA-F]{2}:){5,}[0-9a-fA-F]{2}\b").unwrap(), "<mac>"),
            (Regex::new(r"\b(?:[0-9a-fA-F]{1,4}:){7}[0-9a-fA-F]{1,4}\b").unwrap(), "<ip>"),
            (Regex::new(r"\b(?:[0-9a-fA-F]{1,4}:){1,6}:(?:[0-9a-fA-F]{1,4}:?){0,6}\b").unwrap(), "<ip>"),
            // Access tokens that can appear in logs and environment dumps.
            (Regex::new(r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b").unwrap(), "<secret>"),
            (Regex::new(r"(?i)\bBearer\s+[A-Za-z0-9._~+/=-]{16,}").unwrap(), "Bearer <secret>"),
            (Regex::new(&format!(r"\b(?:{octet}\.){{3}}{octet}\b")).unwrap(), "<ip>"),
        ]
    });
    // Identifiers that sit next to a label: keep the label, hide the value.
    static LABELED: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let labeled = LABELED.get_or_init(|| {
        vec![
            // A graphics card's unique ID (Vulkan's deviceUUID; NVIDIA's is per-card).
            (Regex::new(r"(deviceUUID\s*=\s*)[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}").unwrap(), "${1}<id>"),
            // Steam multiplayer lobbies you joined.
            (Regex::new(r"(\+connect_lobby\s+)\d+").unwrap(), "${1}<lobby>"),
        ]
    });
    let mut out = text.to_string();
    for (re, to) in labeled {
        out = re.replace_all(&out, *to).into_owned();
    }
    for (re, to) in pats {
        let snapshot = out.clone();
        out = re
            .replace_all(&snapshot, |c: &regex::Captures| {
                let whole = c.get(0).unwrap();
                let m = whole.as_str();
                if *to == "<ip>" && looks_like_version(&snapshot, whole.start(), whole.end()) {
                    return m.to_string();
                }
                // Keep obviously harmless addresses that help debugging.
                if *to == "<ip>" && (m == "0.0.0.0" || m.starts_with("127.")) {
                    m.to_string()
                } else {
                    (*to).to_string()
                }
            })
            .into_owned();
    }
    out
}

/// Four dotted numbers that are a version, not a network address: a package version followed by
/// its release number ("steam 1.0.0.85-3"), or a value on a "…Version" line ("conformanceVersion
/// = 1.4.3.0").
/// A dotted number that's a version, not an IP address: `v0.11.0.1`, `shellcheck-py==0.11.0.1`,
/// `pkg@1.2.3.4`, `foo-1.2.3.4`, `version 1.2.3.4`, or followed by `-1` (a package release).
pub(super) fn looks_like_version(text: &str, start: usize, end: usize) -> bool {
    let before = text[..start].chars().next_back();
    if before.is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '@' | '-' | '_'))
        || text[..start].ends_with("==")
        || text[..start].ends_with(">=")
        || text[..start].ends_with("<=")
        || text[..start].ends_with("~=")
    {
        return true;
    }
    let after = &text[end..];
    let mut a = after.chars();
    if a.next() == Some('-') && a.next().is_some_and(|c| c.is_ascii_digit()) {
        return true;
    }
    let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
    text[line_start..start]
        .to_ascii_lowercase()
        .contains("version")
}

pub(super) fn redact_steamid64(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if text[i..].starts_with("7656119")
            && i + 17 <= b.len()
            && b[i..i + 17].iter().all(u8::is_ascii_digit)
            && (i == 0 || !b[i - 1].is_ascii_digit())
            && (i + 17 == b.len() || !b[i + 17].is_ascii_digit())
        {
            out.push_str("<steamid>");
            i += 17;
        } else {
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

pub(super) fn redact_secret_line(line: &str) -> String {
    const KEYS: [&str; 6] = ["TOKEN", "SECRET", "PASSWORD", "PASSWD", "APIKEY", "API_KEY"];
    if let Some((k, _)) = line.split_once('=') {
        let up = k.to_uppercase();
        if !k.contains(' ') && KEYS.iter().any(|s| up.contains(s)) {
            return format!("{k}=<secret>");
        }
    }
    line.to_string()
}
