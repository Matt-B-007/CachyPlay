// SPDX-License-Identifier: GPL-3.0-or-later
//! Everything the game page shows has a place in the bug report, or a reason it's left out.
//!
//! [`COVERED`] lists every field of the game page's data (`GameDetail` and `Insights`) with the
//! report section that shows it, or "left out: why". A test builds that data for a game and fails
//! when a field isn't listed, so a new feature can't be missing from reports unnoticed.

use super::*;

/// (field, where the report shows it — or "left out: why").
#[cfg_attr(not(test), allow(dead_code))]
pub const COVERED: &[(&str, &str)] = &[
    // GameDetail
    ("summary", "the game's heading and Status"),
    ("launch_options", "CachyPlay's settings for this game"),
    ("user_options", "CachyPlay's settings for this game"),
    ("edited_since", "CachyPlay's settings for this game"),
    ("tweaks", "04-user-tweaks.json"),
    ("fix", "Fixes in place"),
    ("proton_runtime", "the game's heading (Runs with)"),
    ("changes", "03-changes.json"),
    (
        "pipeline",
        "left out: a diagram of the same launch line already in the report",
    ),
    ("launches", "Recent starts"),
    (
        "install_dir",
        "left out: a folder path, and the report hides home folders",
    ),
    (
        "standalone_launch_options",
        "CachyPlay's settings for this game",
    ),
    ("crashes", "GPU crashes"),
    ("obs", "CachyPlay's settings for this game"),
    ("display", "CachyPlay's settings for this game"),
    ("saves", "CachyPlay's settings for this game"),
    ("graphics_card", "CachyPlay's settings for this game"),
    ("your_settings", "CachyPlay's settings for this game"),
    ("fix_home", "CachyPlay's settings for this game"),
    // Insights
    (
        "suggestions",
        "Suggested fixes / Other ideas CachyPlay had / Tried and undone",
    ),
    ("this_setup", "What the game ran on"),
    ("this_graphics", "Recent starts (graphics mode per start)"),
    ("crashed_protons", "CachyPlay's settings for this game"),
    ("working", "CachyPlay's settings for this game"),
    ("anti_cheat", "CachyPlay's settings for this game"),
    ("developer_report", "07-for-the-developer.md"),
    (
        "discussions_url",
        "left out: a link the window opens, not evidence",
    ),
    (
        "share_urls",
        "left out: links for sharing a fix, not evidence",
    ),
    ("kept_prefixes", "CachyPlay's settings for this game"),
    ("kept_size", "CachyPlay's settings for this game"),
    ("has_prefix", "the game's heading (Runs with)"),
    ("progress", "Status"),
    ("timeline", "Recent starts"),
    ("find_cause", "Status and Tried and undone"),
    ("layers", "CachyPlay's settings for this game"),
    ("nvidia_report", "05-for-nvidia.md"),
    ("shader_cache_aside", "CachyPlay's settings for this game"),
    ("applied", "Fixes in place"),
    ("changed_since_start", "CachyPlay's settings for this game"),
    ("performance", "CachyPlay's settings for this game"),
    ("engine", "the game's heading (Engine)"),
    ("by_itself", "Protons: set, ran on and tried"),
    ("changed_at_once", "Recent starts (changes between them)"),
    ("in_game", "Recent starts (in-game settings per start)"),
    ("proton_line", "Protons: set, ran on and tried"),
    ("players", "What other players found"),
    ("players_read_up_to", "What other players found"),
    ("proton_pick", "CachyPlay's settings for this game"),
];

fn yes_no(b: bool) -> &'static str {
    if b {
        "yes"
    } else {
        "no"
    }
}

/// "CachyPlay's settings for this game": every per-game setting and record the window shows.
pub fn game_settings_section(
    ctx: &Ctx,
    game: &Game,
    detail: &crate::library::GameDetail,
    ins: &crate::advice::Insights,
) -> String {
    let paths = &ctx.paths;
    let id = game.app_id.as_str();
    let mut l: Vec<String> = Vec::new();
    // How CachyPlay is hooked in, and what the person wrote themselves.
    if let Some(h) = &detail.fix_home {
        l.push(format!(
            "Where the fix lives: {}{}",
            if h.in_steam {
                "in Steam's launch options"
            } else {
                "in CachyPlay"
            },
            if h.by_cachyplay {
                " (put there by CachyPlay)"
            } else {
                ""
            }
        ));
    }
    l.push(format!(
        "Steam launch options: {}",
        if detail.launch_options.trim().is_empty() {
            "none".to_string()
        } else {
            format!("`{}`", detail.launch_options.trim())
        }
    ));
    if !detail.user_options.trim().is_empty() {
        l.push(format!(
            "The person's own part of them: `{}`",
            detail.user_options.trim()
        ));
    }
    if detail.edited_since {
        l.push("The launch options were edited in Steam after CachyPlay set them.".into());
    }
    if let Some(s) = &detail.standalone_launch_options {
        l.push(format!(
            "Launch options for starting without CachyPlay: `{s}`"
        ));
    }
    if let Some(s) = &detail.your_settings {
        l.push(format!("\"Try these settings\": `{s}`"));
    }
    // The compatibility tool and Proton choices.
    if let Some((tool, at)) = crate::compattool::chosen(paths, id) {
        l.push(format!(
            "Proton chosen in CachyPlay: {} (since {}){}",
            crate::compat::friendly(&tool),
            at,
            crate::compattool::chosen_before(paths, id)
                .map(|b| format!("; Undo goes back to {}", crate::compat::friendly(&b)))
                .unwrap_or_default()
        ));
    }
    let avoid = crate::compattool::avoid(paths, id);
    if !avoid.is_empty() {
        l.push(format!(
            "Protons it won't start on by itself (crashed on them): {}",
            avoid
                .iter()
                .map(|t| crate::compat::friendly(t))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if !ins.crashed_protons.is_empty() {
        l.push(format!(
            "Crashes by Proton: {}",
            ins.crashed_protons
                .iter()
                .map(|(t, n)| format!("{} ×{n}", crate::compat::friendly(t)))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    if let Some(p) = &ins.proton_pick {
        l.push(format!(
            "Suggested Proton before a start shows which works: {} ({}): {}",
            p.display,
            p.sure,
            p.reasons.join(" ")
        ));
    }
    // Changes waiting for Steam to close.
    let waiting: Vec<String> = crate::live::queue(paths)
        .into_iter()
        .filter(|a| a.app_id() == id)
        .map(|a| a.describe(&game.name))
        .collect();
    if !waiting.is_empty() {
        l.push(format!(
            "Waiting for Steam to close: {}",
            waiting.join("; ")
        ));
    }
    if !ins.changed_since_start.is_empty() {
        l.push(format!(
            "Changed since the last start: {}",
            ins.changed_since_start.join(", ")
        ));
    }
    // Graphics card, display and capture.
    if let Some(c) = &detail.graphics_card {
        l.push(format!(
            "Use the graphics card: {} ({} vs built-in {}){}",
            if c.on { "on" } else { "off" },
            c.card,
            c.builtin,
            c.last_used
                .as_ref()
                .map(|u| format!("; last start ran on {u}"))
                .unwrap_or_default()
        ));
    }
    let d = &detail.display.settings;
    l.push(if d.gamescope {
        format!(
            "Gamescope: on{}",
            detail
                .display
                .summary
                .as_ref()
                .map(|s| format!(" ({s})"))
                .unwrap_or_default()
        )
    } else {
        "Gamescope: off".into()
    });
    l.push(format!(
        "OBS game capture: {}{}",
        if detail.obs.on || detail.obs.all {
            "on"
        } else {
            "off"
        },
        if detail.obs.all {
            " (for every game)"
        } else {
            ""
        }
    ));
    // Recording, online-only, saves, prefixes, shader cache.
    l.push(format!(
        "Frame-time recording: {}",
        match ins.performance.mode {
            "every" => "every start",
            "next" => "the next start only",
            _ => "off",
        }
    ));
    let notes = crate::notes::load(paths, id);
    l.push(format!(
        "Only online starts count: {}",
        yes_no(notes.online_only)
    ));
    l.push(format!(
        "Save backups: {}",
        if detail.saves.backups.is_empty() {
            if detail.saves.found {
                "none yet (saves found)".to_string()
            } else {
                "none (no saves found)".to_string()
            }
        } else {
            format!(
                "{} (newest {})",
                detail.saves.backups.len(),
                detail.saves.backups[0].created
            )
        }
    ));
    if ins.kept_prefixes > 0 {
        l.push(format!(
            "Proton prefixes kept from resets: {}{}",
            ins.kept_prefixes,
            ins.kept_size
                .as_ref()
                .map(|s| format!(" ({s})"))
                .unwrap_or_default()
        ));
    }
    if ins.shader_cache_aside {
        l.push("The old shader cache is kept aside (Undo puts it back).".into());
    }
    // Vulkan add-ons, anti-cheat, similar games.
    let active: Vec<&str> = ins
        .layers
        .iter()
        .filter(|x| x.active)
        .map(|x| x.name.as_str())
        .collect();
    if !active.is_empty() {
        l.push(format!(
            "Vulkan add-ons loaded into games: {}",
            active.join(", ")
        ));
    }
    if let Some(a) = &ins.anti_cheat {
        l.push(format!(
            "Anti-cheat: {}{}",
            a.kind,
            if a.blocks_linux {
                " (blocks Linux)"
            } else {
                ""
            }
        ));
    }
    if !ins.working.is_empty() {
        l.push(format!(
            "Similar games running well here: {}",
            ins.working
                .iter()
                .take(5)
                .map(|w| format!(
                    "{} on {}",
                    w.name,
                    w.tool
                        .as_deref()
                        .map(crate::compat::friendly)
                        .unwrap_or_else(|| "?".into())
                ))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    }
    let mut s = String::from("\n## CachyPlay's settings for this game\n\n");
    for x in l {
        s.push_str(&format!("- {x}\n"));
    }
    // Frame-time recordings: what each showed.
    if !ins.performance.recordings.is_empty() {
        s.push_str("\nFrame-time recordings (newest first):\n\n");
        for r in ins.performance.recordings.iter().take(5) {
            s.push_str(&format!("- {}: {} ({})\n", r.when, r.verdict, r.numbers));
        }
        if let Some(c) = &ins.performance.compare {
            s.push_str(&format!(
                "- Before and after {}: 1% lows {:.0} → {:.0} fps ({} and {} recordings){}\n",
                c.fix,
                c.before_low,
                c.after_low,
                c.before_count,
                c.after_count,
                if c.helped { ", it helped" } else { "" }
            ));
        }
    }
    s
}

/// "About CachyPlay itself": the fix files, its own health and its updates.
pub fn cachyplay_section(paths: &Paths) -> String {
    let mut l: Vec<String> = Vec::new();
    match crate::fixpacks::record(paths) {
        Some(r) => l.push(format!(
            "Fix files: pack {} ({} games), installed {}",
            r.number, r.games, r.installed_at
        )),
        None => l.push(format!(
            "Fix files: the ones built in (pack {})",
            crate::fixpacks::bundled_number()
        )),
    }
    l.push(match crate::selftest::quick(paths) {
        Ok(_) => "Self-test: passed".into(),
        Err(e) => format!("Self-test: failed ({e:#})"),
    });
    // CachyPlay's own crash traces (the window or helper crashing, not games).
    let mut traces: Vec<(std::time::SystemTime, String)> =
        fs::read_dir(crate::crash::crash_dir(paths))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                Some((
                    e.metadata().ok()?.modified().ok()?,
                    e.file_name().to_string_lossy().into_owned(),
                ))
            })
            .collect();
    traces.sort();
    l.push(match traces.last() {
        None => "CachyPlay's own crash traces: none".into(),
        Some((_, name)) => format!(
            "CachyPlay's own crash traces: {} (newest {name}; attached as logs/last-crash.txt)",
            traces.len()
        ),
    });
    let hist = crate::update::history(paths);
    l.push(if hist.is_empty() {
        "Updates and rollbacks: none recorded".into()
    } else {
        format!(
            "Updates and rollbacks (newest last): {}",
            hist.iter()
                .rev()
                .take(5)
                .rev()
                .cloned()
                .collect::<Vec<_>>()
                .join("; ")
        )
    });
    l.push(format!(
        "An earlier version is kept for Undo update: {}",
        yes_no(!crate::update::prev_files(paths).is_empty())
    ));
    let mut s = String::from("\n## CachyPlay itself\n\n");
    for x in l {
        s.push_str(&format!("- {x}\n"));
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::FakeSteam;

    fn keys(v: &serde_json::Value) -> Vec<String> {
        v.as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// Every field the game page gets is shown in the report or left out on purpose.
    #[test]
    fn the_report_covers_everything_the_game_page_shows() {
        let f = FakeSteam::new();
        let ctx = f.ctx();
        let g = ctx.steam.find_game("1240440").unwrap();
        let detail = crate::library::detail(&ctx, &g, &crate::recipes::Facts::default());
        let ins = crate::advice::insights(&ctx, &g);
        let mut fields = keys(&serde_json::to_value(&detail).unwrap());
        fields.extend(keys(&serde_json::to_value(&ins).unwrap()));
        let missing: Vec<&String> = fields
            .iter()
            .filter(|k| !COVERED.iter().any(|(c, _)| c == k))
            .collect();
        assert!(
            missing.is_empty(),
            "The game page has data the report doesn't cover: {missing:?}. Add each to COVERED in report/coverage.rs with the report section that shows it, or \"left out: why\"."
        );
        // Every section named exists in a real report.
        let r = create_with(&f.paths(), Some(&ctx), Some(&g), None).unwrap();
        let text = r.text;
        for heading in [
            "CachyPlay's settings for this game",
            "CachyPlay itself",
            "PC check",
        ] {
            assert!(
                text.contains(heading) || r.files.iter().any(|x| x.contains(heading)),
                "no {heading:?} in the report"
            );
        }
        let section = game_settings_section(&ctx, &g, &detail, &ins);
        for want in [
            "Gamescope:",
            "OBS game capture:",
            "Frame-time recording:",
            "Only online starts count:",
            "Save backups:",
            "Steam launch options:",
        ] {
            assert!(section.contains(want), "missing {want:?} in:\n{section}");
        }
    }
}
