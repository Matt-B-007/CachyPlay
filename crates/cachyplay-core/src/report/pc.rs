// SPDX-License-Identifier: GPL-3.0-or-later
//! The report's "This PC" section: graphics card and driver, the Protons installed, what Steam
//! and CachyPlay are set to, and the notices CachyPlay is showing. Read from files only.

use crate::manage::Ctx;
use crate::paths::Paths;

/// A Proton's name as people know it: the installed tool's own name when it's there.
fn tool_name(tools: &[crate::compat::Tool], name: &str) -> String {
    tools
        .iter()
        .find(|t| {
            crate::advice::same_tool(&t.name, name) || crate::advice::same_tool(&t.folder, name)
        })
        .map(|t| t.display.clone())
        .unwrap_or_else(|| crate::compat::friendly(name))
}

fn on_off(b: bool) -> &'static str {
    if b {
        "on"
    } else {
        "off"
    }
}

pub fn pc_section(paths: &Paths, ctx: Option<&Ctx>) -> String {
    let mut s = String::from("\n## This PC\n\n");
    let sys = crate::library::system_info(&crate::pccheck::Root::system());
    s.push_str(&format!(
        "- Graphics: {}{}\n",
        // The model from the NVIDIA driver when it's known ("NVIDIA GeForce RTX 5090"), rather
        // than the generic name the PCI list gives.
        crate::report::details::nvidia_model(&crate::report::details::Sources::system(paths))
            .or(sys.gpu.clone())
            .unwrap_or_else(|| "unknown card".into()),
        sys.driver
            .as_deref()
            .map(|d| format!(", driver {d}"))
            .unwrap_or_else(|| ", driver version not readable".into())
    ));
    let settings = crate::update::Settings::load_read_only(paths);
    if let Some(c) = ctx {
        let tools = crate::compat::installed(&c.steam.root, &c.steam.library_folders());
        let names: Vec<String> = tools
            .iter()
            .map(|t| match crate::protonbuilds::build_of(&t.path) {
                Some(b) if !t.display.contains(&b) && !b.contains(&t.display) => {
                    format!("{} (build {b})", t.display)
                }
                _ => t.display.clone(),
            })
            .collect();
        s.push_str(&format!(
            "- Protons installed: {}\n",
            if names.is_empty() {
                "none found".to_string()
            } else {
                names.join(", ")
            }
        ));
        // Steam keeps its default under the AppID "0".
        s.push_str(&format!(
            "- Steam's default Proton: {}\n",
            match c.steam.compat_tool("0") {
                Some(t) => tool_name(&tools, &t),
                None => "not set (Steam picks one for each game)".into(),
            }
        ));
        s.push_str(&format!(
            "- Newest GE-Proton online: {}\n",
            match crate::protonnews::cached(paths) {
                Some(r) => r.tag,
                None if !settings.daily_check =>
                    "not checked (the daily update check is off)".into(),
                None => "not checked yet".into(),
            }
        ));
        let dismissed = crate::notices::load(paths);
        let hidden = |id: &str, key: &str| {
            if dismissed.get(id).is_some_and(|k| k == key) {
                " (dismissed)"
            } else {
                ""
            }
        };
        let mut notices: Vec<String> = Vec::new();
        if let Some(n) = crate::protonnews::notice(paths, &tools) {
            notices.push(format!(
                "{} is out, {} installed{}",
                n.latest,
                n.installed,
                hidden("ge-proton", &n.latest)
            ));
        }
        for m in crate::compat::missing_tools(c) {
            notices.push(format!(
                "{} is set to {}, which isn't installed any more{}",
                m.game,
                m.tool,
                hidden(&format!("missing:{}", m.app_id), &m.tool)
            ));
        }
        if !notices.is_empty() {
            s.push_str(&format!("- Proton notices: {}\n", notices.join("; ")));
        }
    }
    s.push_str(&format!(
        "- CachyPlay settings: daily update check {}; tray {}; turn on for new games {}; Steam compatibility tool (experimental) {}; ProtonDB {}; ask when a game closes {}\n",
        on_off(settings.daily_check),
        on_off(settings.tray),
        on_off(settings.auto_on_new),
        on_off(settings.compat_tool),
        on_off(settings.protondb),
        on_off(settings.ask_on_close),
    ));
    s
}

/// "49 min", "5 hours", "3 days": how long before the report something happened.
pub fn before(secs: u64) -> String {
    match secs {
        s if s < 3600 => format!("{} min", (s / 60).max(1)),
        s if s < 86_400 => {
            let h = s / 3600;
            format!("{h} hour{}", if h == 1 { "" } else { "s" })
        }
        // Rounded: 2 days 20 hours reads as 3 days.
        s => {
            let d = (s + 43_200) / 86_400;
            format!("{d} day{}", if d == 1 { "" } else { "s" })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_before_the_report_reads_naturally() {
        assert_eq!(before(10), "1 min");
        assert_eq!(before(49 * 60), "49 min");
        assert_eq!(before(3600), "1 hour");
        assert_eq!(before(5 * 3600 + 59), "5 hours");
        assert_eq!(before(86_400), "1 day");
        assert_eq!(before(2 * 86_400 + 20 * 3600), "3 days");
    }
}
