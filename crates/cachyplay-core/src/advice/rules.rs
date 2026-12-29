// SPDX-License-Identifier: GPL-3.0-or-later
//! The suggestion rules: each one is a fixed check over the evidence, with its reasons.

use super::*;

pub fn suggest(ev: &Evidence) -> Vec<Suggestion> {
    let mut out = Vec::new();
    let game_events = ev.game_events();
    let programs = ev.crashed_programs();
    // Display errors (a monitor waking) aren't crashes: they don't make "several programs".
    let gpu_events: Vec<CrashEvent> = ev
        .events
        .iter()
        .filter(|e| !crashmatch::display_only(e))
        .cloned()
        .collect();
    let several = crashmatch::several_programs_near(&gpu_events, &ev.sessions);
    let gpu_trouble = !game_events.is_empty()
        || several
        || ev
            .log_findings
            .iter()
            .any(|f| f == "gpu_reset" || f == "vulkan_present");
    let failed_launches = ev.launches.iter().filter(|l| l.failed).count();

    let crash_line = || -> Option<String> {
        if several {
            Some(format!(
                "The GPU driver crashed in {} different programs: {}.",
                programs.len(),
                programs.join(", ")
            ))
        } else if !game_events.is_empty() {
            Some(format!(
                "{} hit GPU driver errors {}.",
                ev.game_name,
                plural(game_events.len(), "time", "times")
            ))
        } else {
            None
        }
    };

    let all_crashes: Vec<&CrashEvent> = ev.events.iter().collect();
    let runs = ev.runs(&all_crashes);
    let trouble = history::trouble(&runs);
    let day = |t: DateTime| t.strftime("%b %-d").to_string();
    let others_fine = |since: DateTime| -> Vec<String> {
        history::others_ran_fine(
            &ev.sessions,
            &ev.app_id,
            since,
            crate::clock::mins(60),
            &all_crashes,
        )
        .into_iter()
        .take(2)
        .map(|s| {
            format!(
                "{} ran {} on {}",
                ev.names
                    .get(&s.app_id)
                    .cloned()
                    .unwrap_or_else(|| format!("AppID {}", s.app_id)),
                history::duration_text(s.duration().unwrap_or_default()),
                day(s.start)
            )
        })
        .collect()
    };

    // 00. Set to a Proton that isn't installed any more: Steam can't use it.
    if let Some(name) = ev.forced_tool.as_deref().filter(|n| {
        !n.is_empty()
            && !n.starts_with("proton_")
            && !n.to_ascii_lowercase().starts_with("steamlinuxruntime")
            && *n != "cachyplay"
            && !ev.tools.iter().any(|t| t.name == *n || t.folder == *n)
    }) {
        let replacement = crate::compat::replacement_for(name, &ev.tools);
        out.push(Suggestion {
            id: "proton_missing".into(),
            title: format!("{} isn't installed any more", crate::compat::friendly(name)),
            why: vec![
                format!("{} is set to it in Steam, so Steam can't start the game with it.", ev.game_name),
                "Proton versions go when ProtonUp-Qt removes old ones, or when their package is uninstalled.".into(),
            ],
            steps: vec![match &replacement {
                Some(t) => format!("Switch to {} with the button below, or pick another one in Steam: right-click {} → Properties → Compatibility.", t.display, ev.game_name),
                None => format!("Pick another one in Steam: right-click {} → Properties → Compatibility.", ev.game_name),
            }],
            switch_tool: replacement,
            priority: 1,
            confidence: Confidence::Likely,
            ..Default::default()
        });
    }

    // 0a. It worked, the graphics driver updated, and it has crashed since. Trying another Proton
    //     comes first (a minute, and a driver update can change which Proton gets on with a
    //     game); going back to the old driver after that.
    let streak = super::driver::streak(ev);
    let mut driver_regression = false;
    if let Some((s, u)) = streak
        .as_ref()
        .and_then(|s| s.driver_change.as_ref().map(|u| (s, u)))
    {
        driver_regression = true;
        let since: Vec<&history::Run> = runs
            .iter()
            .filter(|r| r.session.start >= s.first_bad && r.outcome.bad())
            .collect();
        let crashed = since
            .iter()
            .filter(|r| r.outcome == history::Outcome::Crashed)
            .count();
        let mut why = vec![
            format!(
                "It ran normally on {} ({}).",
                day(s.last_good),
                history::duration_text(crate::clock::secs(s.last_good_secs))
            ),
            format!(
                "The graphics driver updated on {} ({} {} → {}).",
                u.at.strftime("%b %-d at %H:%M"),
                u.package,
                u.from,
                u.to
            ),
            format!(
                "Since then, {} {} crashed{}.",
                if since.len() == crashed {
                    "every start"
                } else {
                    "starts"
                },
                if since.len() == 1 { "has" } else { "have" },
                if crashed > 0 {
                    format!(
                        " ({} with a GPU driver crash)",
                        plural(crashed, "start", "starts")
                    )
                } else {
                    String::new()
                }
            ),
        ];
        let others: Vec<String> = ev
            .events
            .iter()
            .filter(|e| {
                e.at > u.at
                    && e.app_id.as_deref() != Some(ev.app_id.as_str())
                    && !crashmatch::display_only(e)
            })
            .filter_map(|e| match &e.app_id {
                Some(id) => ev.names.get(id).cloned(),
                None => e.faults[0]
                    .process
                    .clone()
                    .filter(|p| !p.is_empty() && p != "?")
                    .map(|p| format!("\"{p}\"")),
            })
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        if !others.is_empty() {
            why.push(format!(
                "Other programs hit GPU errors after the update too: {}.",
                others.join(", ")
            ));
        }
        let fine = others_fine(u.at);
        if !fine.is_empty() {
            why.push(format!(
                "Other games ran fine on the new driver ({}), so it may be how this game and this driver get along.",
                fine.join("; ")
            ));
        }
        // A newer build of the Proton it worked on is the obvious first try.
        let newer = s.last_good_tool.as_deref().and_then(|last| {
            ev.tools
                .iter()
                .filter(|t| {
                    crate::compat::family(&t.name) == crate::compat::family(last)
                        && crate::compat::version_key(&t.name) > crate::compat::version_key(last)
                })
                .max_by(|a, b| {
                    crate::compat::version_key(&a.name).cmp(&crate::compat::version_key(&b.name))
                })
                .map(|t| (t.display.clone(), crate::compat::friendly(last)))
        });
        let first_step = match newer {
            Some((n, last)) => format!("First try another Proton version for this game: {n} is newer than {last}, which it worked on. A driver update can change which Proton works with a game, and it only takes a minute to try."),
            None => "First try another Proton version for this game (in Steam: right-click the game → Properties → Compatibility). A driver update can change which Proton works with a game, and it only takes a minute to try.".into(),
        };
        out.push(Suggestion {
            id: "driver_regression".into(),
            title: format!("This started with the {} graphics driver update", day(u.at)),
            why,
            steps: vec![
                first_step,
                format!("If no Proton works: go back to the driver from before {}. Restart and pick a snapshot from before the update in the boot menu (CachyOS keeps them), or use Snapper/Timeshift.", day(u.at)),
                format!("If the old driver fixes it, report it on forums.developer.nvidia.com: {} hangs where {} didn't. Attach a CachyPlay bug report.", base_version(&u.to), base_version(&u.from)),
            ],
            priority: 4,
            confidence: Confidence::Likely,
            ..Default::default()
        });
    }

    // 0b. Another kernel is installed (the LTS one, usually) with its NVIDIA module: booting it is
    //     the cheapest test of whether a kernel or NVIDIA module update caused GPU hangs. Offered
    //     when the hangs started after a kernel update, or have survived several Protons.
    if let Some(k) = ev.other_kernels.first() {
        let crashes = ev.game_events().len();
        let after_kernel = super::driver_context(ev)
            .and_then(|c| c.closest)
            .is_some_and(|u| u.package.starts_with("linux"));
        let protons = super::proton::crashed_on(ev).len();
        if crashes >= 3 && (after_kernel || protons >= 3) {
            let mut why = Vec::new();
            if after_kernel {
                why.push("The crashes started after a kernel update, which rebuilds the NVIDIA module with it.".to_string());
            }
            if protons >= 3 {
                why.push(format!("It crashed the same way on {protons} different Proton versions, so the cause is likely below Proton: the kernel, the driver or the card."));
            }
            why.push(format!(
                "{} ({}) is installed with its own NVIDIA module, so booting it tests a different kernel without downgrading anything.",
                k.package, k.release
            ));
            if let Some(v) = &ev.nvidia_driver {
                why.push(format!(
                    "It loads the same NVIDIA driver ({v}) as your current kernel, so this tests the kernel only, not the driver. A driver bug crashes the same way on both."
                ));
            }
            out.push(Suggestion {
                id: "other_kernel".into(),
                title: format!("Test once on your other kernel ({})", k.package),
                why,
                steps: vec![
                    format!("Restart, and pick {} in the boot menu.", k.package),
                    format!("Start the game from {} and play past a clean run's length.", crate::launchers::launcher_name(&ev.app_id)),
                    format!("If it holds, the newer kernel or its NVIDIA module is the cause: keep using {} for now and report it to CachyOS (and NVIDIA) with a CachyPlay bug report. If it crashes the same way, the kernel isn't the cause.", k.package),
                ],
                priority: 15,
                confidence: Confidence::Possible,
                ..Default::default()
            });
        }
    }

    // 0c. RTX 50-series (Blackwell) card hanging with Xid 109: a known NVIDIA driver problem,
    //     seen across many games through VKD3D-Proton. Several fast screens make it more likely.
    let blackwell_hangs = ev
        .gpu_model
        .as_deref()
        .is_some_and(crate::report::details::is_blackwell)
        && ev
            .game_events()
            .iter()
            .any(|e| e.faults.iter().any(|f| f.xid == Some(109)));
    if blackwell_hangs {
        out.push(Suggestion {
            id: "blackwell_xid109".into(),
            title: "A known NVIDIA driver problem on RTX 50 cards".into(),
            why: vec![
                format!(
                    "Your {} hung with NVIDIA Xid 109 (CTX SWITCH TIMEOUT). On RTX 50-series cards this is a known driver bug that hits many games, not just this one.",
                    ev.gpu_model.clone().unwrap_or_default()
                ),
                "Game settings rarely fix it for good; a driver update from NVIDIA does. Until then, the setup around the card can make it rarer.".into(),
                xid109_checked(ev),
            ],
            steps: vec![
                "Test with fewer or slower screens: turn off the screens you don't need while playing, and set the main one to 144 Hz or less. If it holds, you've found what triggers it.".into(),
                "Right after the next hang, before restarting, run `sudo nvidia-bug-report.sh` and report it on forums.developer.nvidia.com (Linux category). Attach that file and a CachyPlay bug report: its NVIDIA part is written for them.".into(),
                "Watch for a new NVIDIA driver and test it when it arrives.".into(),
            ],
            priority: 6,
            confidence: Confidence::Likely,
            ..Default::default()
        });
    }

    // 0d. The same hang on any other NVIDIA card: it isn't only an RTX 50 problem.
    let nvidia_hangs = ev
        .game_events()
        .iter()
        .any(|e| e.faults.iter().any(|f| f.xid == Some(109)));
    if let Some(card) = ev
        .gpu_model
        .as_deref()
        .filter(|_| nvidia_hangs && !blackwell_hangs)
    {
        out.push(Suggestion {
            id: "nvidia_xid109".into(),
            title: "A known kind of NVIDIA driver hang".into(),
            why: vec![
                format!("Your {card} hung with NVIDIA Xid 109 (CTX SWITCH TIMEOUT): the game's graphics work got stuck and the driver gave up on it. The game can keep running with a frozen picture."),
                "It's reported on RTX 30 and RTX 50 cards, in many games run through Proton, so it says little about your card being faulty.".into(),
                xid109_checked(ev),
            ],
            steps: vec![
                "Try another Proton generation first (see the suggestions): that changes how the game talks to the driver.".into(),
                "Take off any overclock or undervolt while testing.".into(),
                "Right after the next hang, before restarting, save a CachyPlay bug report: its NVIDIA part is written for forums.developer.nvidia.com (Linux category).".into(),
            ],
            priority: 27,
            confidence: Confidence::Possible,
            ..Default::default()
        });
    }

    // 0. It worked, the game updated, and it has failed every start since: the update is the
    //    most likely cause, more than a driver that other games still run fine on.
    let mut update_rule = false;
    if let (Some(t), Some(up)) = (&trouble, ev.game_updated) {
        let after_good = t.last_good.is_none_or(|g| up >= g.session.start);
        if after_good
            && up <= t.first_bad()
            && crate::clock::between(up, t.first_bad()) <= crate::clock::days(30)
        {
            update_rule = true;
            let mut why = Vec::new();
            if let Some(g) = t.last_good {
                why.push(format!(
                    "It ran normally on {} ({}).",
                    day(g.session.start),
                    history::duration_text(g.session.duration().unwrap_or_default())
                ));
            }
            why.push(format!("Steam updated the game on {}.", day(up)));
            let crashes = t.crash_count();
            why.push(format!(
                "Since {}, all {} starts failed{}.",
                day(t.first_bad()),
                t.since.len(),
                if crashes > 0 {
                    format!(
                        " ({} with a GPU driver crash)",
                        plural(crashes, "start", "starts")
                    )
                } else {
                    " within a few minutes".to_string()
                }
            ));
            let fine = others_fine(t.first_bad());
            if !fine.is_empty() {
                why.push(format!(
                    "Other games still run fine: {}. So your driver and PC are OK.",
                    fine.join("; ")
                ));
            }
            out.push(Suggestion {
                id: "game_update".into(),
                title: format!("This started with the game's {} update", day(up)),
                why,
                steps: vec![
                    "Check the game's news and discussions in Steam for a known problem with this update. Developers often post a fix or a workaround.".into(),
                    "If the game added new graphics options (frame generation, upscaling, ray tracing), turn them off and try again.".into(),
                    "Report it to the developer and attach a CachyPlay bug report for this game. It shows the crash started with their update.".into(),
                ],
                priority: 5,
                ..Default::default()
            });
        }
    }

    // 0b. Launch options in the wrong order (a setting after the game, or a game option before it).
    if let Some((bad, fixed)) = misplaced_launch_options(&ev.user_options) {
        // While CachyPlay is on, it moves misplaced settings to the right place itself.
        let handled = ev.cachyplay_on && bad.iter().all(|b| b.contains('='));
        out.push(Suggestion {
            id: "launch_options_order".into(),
            title: "Fix the order of your launch options".into(),
            why: vec![
                format!("Your launch options are: {}", ev.user_options.trim()),
                if handled {
                    format!(
                        "{} {} in the wrong place for Steam, but CachyPlay moves {} to the right place while it's on, so {} working now. It only matters if you turn CachyPlay off.",
                        bad.join(" "),
                        if bad.len() == 1 { "is" } else { "are" },
                        if bad.len() == 1 { "it" } else { "them" },
                        if bad.len() == 1 { "it's" } else { "they're" }
                    )
                } else {
                    format!(
                        "{} {} in the wrong place, so Steam passes {} to the game as plain text and {} nothing.",
                        bad.join(" "),
                        if bad.len() == 1 { "is" } else { "are" },
                        if bad.len() == 1 { "it" } else { "them" },
                        if bad.len() == 1 { "it does" } else { "they do" }
                    )
                },
            ],
            confidence: if handled { Confidence::Unsure } else { Confidence::Possible },
            steps: vec![
                "Settings like NAME=value go before %command%. Game options like -dx11 go after it.".into(),
                format!("In Steam: right-click the game → Properties → Launch options, and change it to: {fixed}"),
            ],
            priority: if handled { 85 } else { 8 },
            ..Default::default()
        });
    }

    // 0c. Another compatibility tool (Proton version).
    if ev.uses_proton && (trouble.is_some() || !game_events.is_empty() || ev.froze()) {
        out.extend(compat_suggestion(ev, trouble.as_ref(), &day));
    }

    // 1. Third-party Vulkan add-ons loaded into every game.
    let suspects: Vec<&Layer> = ev.layers.iter().filter(|l| l.suspect()).collect();
    if gpu_trouble && !suspects.is_empty() {
        let mut why: Vec<String> = crash_line().into_iter().collect();
        why.push(format!(
            "These add-ons load into every game: {}.",
            suspects
                .iter()
                .map(|l| vklayers::friendly(l))
                .collect::<Vec<_>>()
                .join("; ")
        ));
        if several {
            why.push("Every crashing game had them loaded, so they're a prime suspect.".into());
        }
        out.push(Suggestion {
            id: "disable_vulkan_layers".into(),
            title: "Turn off the extra Vulkan add-ons for this game".into(),
            why,
            fix: Some(fix(
                "disable_vulkan_layers",
                crate::fixes::plain_label("disable_vulkan_layers").unwrap_or_default(),
                &[(
                    "VK_LOADER_LAYERS_DISABLE",
                    &vklayers::disable_value(&suspects),
                )],
                &[],
                false,
            )),
            steps: vec![],
            status: ev.status_of("disable_vulkan_layers"),
            priority: if several { 10 } else { 20 },
            ..Default::default()
        });
    }

    // 2. A graphics driver update shortly before system-wide trouble (unless 0a already said so).
    if several && !driver_regression {
        let ctx = driver_context(ev);
        let mut why: Vec<String> = crash_line().into_iter().collect();
        let fmt_gap = |from: DateTime, to: DateTime| {
            let h = crate::clock::between(from, to).as_hours();
            if h < 48 {
                format!("{h} hour{}", if h == 1 { "" } else { "s" })
            } else {
                format!("{} days", h / 24)
            }
        };
        let mut priority = 15;
        let closest = ctx.as_ref().and_then(|c| c.closest);
        if let (Some(c), Some(u)) = (&ctx, closest) {
            let rebuild = u.package.starts_with("linux");
            why.push(format!(
                "{} was updated from {} to {} on {}, {} before {}'s first crash{}.",
                u.package,
                u.from,
                u.to,
                u.at.strftime("%b %-d at %H:%M"),
                fmt_gap(u.at, c.first_crash),
                ev.game_name,
                if rebuild {
                    " (the kernel and its NVIDIA module)"
                } else {
                    ""
                }
            ));
            if let Some(v) = c.version_change.filter(|v| !std::ptr::eq(*v, u)) {
                why.push(format!(
                    "Before that crash, the driver itself last changed on {} ({} {} → {}).",
                    v.at.strftime("%b %-d"),
                    v.package,
                    v.from,
                    v.to
                ));
            }
            if let Some(note) = super::driver::still_crashing_note(ev, c) {
                why.push(note);
            }
            if let Some(note) = ran_after_note(c) {
                why.push(note);
            }
        } else if let Some(c) = &ctx {
            if let Some(a) = c.after.first() {
                why.push(format!(
                    "No driver update came before the crashes started; {} ({}) came after, so it isn't the cause.",
                    a.package,
                    a.at.strftime("%b %-d")
                ));
                priority = 50;
            }
        }
        why.push("Problems that start in several games at once usually come from the driver, not the games.".into());
        if let Some(u) = closest {
            let fine = others_fine(u.at);
            if !ev.nvidia_switch_helped.is_empty() {
                why.push(format!(
                    "{} stopped crashing once an NVIDIA-specific Vulkan feature was switched off (and not with other changes alone), which points at how this driver handles it, even though other games run fine.",
                    ev.nvidia_switch_helped.join(" and ")
                ));
            } else if !fine.is_empty() {
                why.push(format!(
                    "But other games ran fine on this same driver ({}), so a broken driver is less likely.",
                    fine.join("; ")
                ));
                priority = 50;
            }
            if let Some(t) = &trouble {
                if t.first_bad() < u.at {
                    why.push(format!(
                        "{} started failing on {}, before this update.",
                        ev.game_name,
                        day(t.first_bad())
                    ));
                    priority = 50;
                }
            }
        }
        out.push(Suggestion {
            id: "driver_rollback".into(),
            title: "Check whether a driver update caused this".into(),
            why,
            fix: None,
            steps: vec![
                "If the games worked before that update: restart and pick a snapshot from before it in the boot menu (CachyOS keeps them), or use Snapper/Timeshift.".into(),
                "If that fixes it, stay on the older driver until a newer one comes out, and report the problem on the NVIDIA developer forum with a CachyPlay bug report.".into(),
            ],
            status: Status::New,
            priority,
            ..Default::default()
        });
        out.push(Suggestion {
            id: "gpu_stock_clocks".into(),
            title: "Test with the GPU at stock settings".into(),
            why: vec!["Unstable GPU clocks or undervolting cause this kind of driver error in any game.".into()],
            fix: None,
            steps: vec!["If you use LACT, GreenWithEnvy or nvidia-settings to overclock or undervolt, reset to defaults and test again.".into()],
            status: Status::New,
            priority: 45,
            ..Default::default()
        });
    }

    // 3. Only this game, and it updated recently.
    if !several && !game_events.is_empty() && !update_rule {
        let first = game_events.iter().map(|e| e.at).min();
        let mut why: Vec<String> = crash_line().into_iter().collect();
        if let (Some(up), Some(first)) = (ev.game_updated, first) {
            if up <= first && crate::clock::between(up, first) <= crate::clock::days(30) {
                why.push(format!(
                    "The game updated on {}, before these crashes.",
                    up.strftime("%b %-d")
                ));
            }
        }
        why.push("No other game is crashing, so the problem is specific to this game.".into());
        let steps = vec![
            "Report it to the game's developer and attach a CachyPlay bug report for this game."
                .into(),
        ];
        out.push(Suggestion {
            id: "game_specific".into(),
            title: "Tell the game's developer".into(),
            why,
            fix: None,
            steps,
            status: Status::New,
            priority: 25,
            ..Default::default()
        });
    }

    // 4. Unity game failing to present frames: run in a window.
    if ev.is_unity && ev.log_findings.iter().any(|f| f == "vulkan_present") {
        out.push(Suggestion {
            id: "unity_windowed".into(),
            title: "Start the game in a window".into(),
            why: vec![format!(
                "{}'s Unity log shows a failure while putting frames on screen.",
                ev.game_name
            )],
            fix: Some(fix(
                "unity_windowed",
                "Start in a window",
                &[],
                &["-screen-fullscreen", "0"],
                false,
            )),
            steps: vec![],
            status: ev.status_of("unity_windowed"),
            priority: 30,
            ..Default::default()
        });
    }

    // 5. Missing Windows runtime.
    if ev.log_findings.iter().any(|f| f == "missing_dll") {
        out.push(Suggestion {
            id: "install_runtime".into(),
            title: "Install the missing Windows runtime".into(),
            why: vec!["The Proton log shows a Windows library the game needs is missing.".into()],
            fix: None,
            steps: vec![format!(
                "Run: protontricks {} vcrun2022 (one-click install arrives in CachyPlay 0.2.0).",
                ev.app_id
            )],
            status: Status::New,
            priority: 20,
            ..Default::default()
        });
    }

    // 6. Not enough information yet: capture the details of the next crash. The detailed Proton
    // log, and VKD3D-Proton's GPU hang trace ("breadcrumbs": the last commands the card finished),
    // which shows what hung. Also when the only Proton log is older than the latest crash.
    let latest_crash = game_events.iter().map(|e| e.at).max();
    let stale_log = match (ev.proton_log_written, latest_crash) {
        (Some(w), Some(c)) => w < c - crate::clock::secs(600),
        _ => false,
    };
    if (gpu_trouble || failed_launches > 0) && (!ev.has_proton_log || stale_log) && ev.uses_proton {
        out.push(Suggestion {
            id: "capture_proton_log".into(),
            title: "Capture the details of the next crash".into(),
            why: vec![if stale_log {
                "The only Proton log is from an earlier start, so the latest crashes have no details.".into()
            } else {
                "There's no Proton log yet, so the game's own view of the crash is missing.".into()
            }, "For one start, Proton writes a detailed log, and VKD3D-Proton notes the last graphics commands the card finished, which shows what hung. It's added to any VKD3D_CONFIG you already use.".into()],
            fix: Some(fix(
                "capture_proton_log",
                "Capture crash details (next start only)",
                &[("PROTON_LOG", "1"), ("VKD3D_CONFIG", "breadcrumbs")],
                &[],
                true,
            )),
            steps: vec!["Play until it crashes, then save a bug report for this game: the details go into it. It turns itself off after that start.".into()],
            status: ev.status_of("capture_proton_log"),
            priority: 40,
            ..Default::default()
        });
    }

    let trouble_here = trouble.is_some() || !game_events.is_empty();

    // 7. Unity games stuck on Direct3D 11: try the graphics modes the working games use.
    // Keep showing these while one is on or has been tried, even though the game's log then names
    // the forced mode instead of Direct3D 11 (otherwise the card, and its Undo, disappears).
    let mode_fix_used = ["unity_d3d12", "unity_vulkan"].iter().any(|id| {
        ev.fixes.fixes.iter().any(|f| f.id == *id) || ev.tries.tries.iter().any(|t| t.id == *id)
    });
    // Heads-up for a game that hasn't had a problem yet: similar games here needed Direct3D 12.
    let similar_d3d12: Vec<&str> = ev
        .worked_elsewhere
        .iter()
        .filter(|(_, id, _)| id == "unity_d3d12")
        .map(|(g, _, _)| g.as_str())
        .collect();
    if let (Some(u), false, false, false) = (
        ev.unity.as_ref(),
        trouble_here,
        mode_fix_used,
        similar_d3d12.is_empty(),
    ) {
        if u.graphics.as_deref() == Some("Direct3D 11") {
            out.push(Suggestion {
                id: "unity_d3d12".into(),
                title: "Heads-up: similar games here needed Direct3D 12".into(),
                why: vec![
                    format!(
                        "{} {} on this PC: same Unity version and graphics mode as {}, and {} hung the graphics card (NVIDIA Xid 109) in Direct3D 11 and run fine in Direct3D 12.",
                        similar_d3d12.join(" and "),
                        if similar_d3d12.len() == 1 { "is" } else { "are" },
                        ev.game_name,
                        if similar_d3d12.len() == 1 { "it" } else { "they" }
                    ),
                    format!("{} hasn't had a problem yet, so this is optional. It only works if the developer included Direct3D 12; if the game won't start, undo it.", ev.game_name),
                ],
                fix: Some(fix("unity_d3d12", "Start in Direct3D 12", &[], &["-force-d3d12"], false)),
                status: ev.status_of("unity_d3d12"),
                priority: 0,
                confidence: Confidence::Possible,
                heads_up: true,
                ..Default::default()
            });
        }
    }
    if let Some(u) = ev.unity.as_ref().filter(|_| trouble_here || mode_fix_used) {
        if u.graphics.as_deref() == Some("Direct3D 11") || mode_fix_used {
            let mut why: Vec<String> = Vec::new();
            why.push(format!(
                "{} draws with Direct3D 11{} by default, which Proton turns into Vulkan with DXVK.",
                ev.game_name,
                if u.forced && u.graphics.as_deref() == Some("Direct3D 11") {
                    " (the game picks it at start)"
                } else {
                    ""
                }
            ));
            let d3d12_users: Vec<&str> = ev
                .working
                .iter()
                .filter(|w| w.tool.is_some())
                .map(|w| w.name.as_str())
                .take(2)
                .collect();
            if !d3d12_users.is_empty() {
                why.push(format!(
                    "Games that run fine here ({}) use a different graphics path.",
                    d3d12_users.join(", ")
                ));
            }
            why.push("Unity games can often be told to use Direct3D 12 or Vulkan instead. It only works if the developer included it; if the game won't start, undo it.".into());
            out.push(Suggestion {
                id: "unity_d3d12".into(),
                title: "Try the game's Direct3D 12 mode".into(),
                why: why.clone(),
                fix: Some(fix(
                    "unity_d3d12",
                    "Start in Direct3D 12",
                    &[],
                    &["-force-d3d12"],
                    false,
                )),
                status: ev.status_of("unity_d3d12"),
                priority: 22,
                confidence: Confidence::Possible,
                ..Default::default()
            });
            out.push(Suggestion {
                id: "unity_vulkan".into(),
                title: "Try the game's Vulkan mode".into(),
                why,
                fix: Some(fix(
                    "unity_vulkan",
                    "Start in Vulkan",
                    &[],
                    &["-force-vulkan"],
                    false,
                )),
                status: ev.status_of("unity_vulkan"),
                priority: 27,
                confidence: Confidence::Unsure,
                ..Default::default()
            });
        }
        // 8. The game's own frame generation.
        if u.frame_generation {
            out.push(Suggestion {
                id: "game_frame_generation".into(),
                title: "Turn off the game's frame generation".into(),
                why: vec![
                    format!("{}'s log shows it turns on its own frame generation.", ev.game_name),
                    "Frame generation is new in many games and a common cause of crashes, especially stacked with other frame-generation add-ons.".into(),
                ],
                steps: vec![
                    "In the game: Settings → Graphics → turn off Frame Generation (it may be called FSR 3 Frame Gen, XeSS-FG or DLSS-FG).".into(),
                    "If it crashes before you can reach the settings, try the Direct3D 12 suggestion first, then change it.".into(),
                ],
                priority: 12,
                confidence: Confidence::Possible,
                ..Default::default()
            });
        }
    }

    // 9. Anti-cheat that blocks Linux: say so before anyone wastes time on fixes.
    if let Some(a) = &ev.anti_cheat {
        // A game that plays for minutes and then hangs the graphics card got past its anti-cheat:
        // that's not what's wrong, so it isn't offered for GPU crashes.
        let gpu_crashes_only = !ev.game_events().is_empty();
        if a.blocks_linux || failed_launches > 0 || (trouble_here && !gpu_crashes_only) {
            out.push(Suggestion {
                id: "anti_cheat".into(),
                title: if a.blocks_linux {
                    "This game's anti-cheat blocks Linux".into()
                } else {
                    format!("This game uses {}", a.kind)
                },
                why: vec![if a.blocks_linux {
                    format!("{}'s {} doesn't allow Linux or Steam Deck players online. No setting on your PC can change that.", ev.game_name, a.kind)
                } else {
                    format!("{} ships {}. Developers have to turn on Linux support for it; if they haven't, online play fails no matter what you change.", ev.game_name, a.kind)
                }],
                steps: vec!["Check the game's status on areweanticheatyet.com and ProtonDB before trying other fixes.".into()],
                priority: if a.blocks_linux { 1 } else { 35 },
                confidence: if a.blocks_linux { Confidence::Likely } else { Confidence::Unsure },
                ..Default::default()
            });
        }
    }

    // 9b. The game drew on the weak graphics chip built into the processor or motherboard.
    if let Some(l) = ev
        .launches
        .iter()
        .rev()
        .find(|l| l.gpu_integrated.is_some())
    {
        if l.gpu_integrated == Some(true) {
            out.push(Suggestion {
                id: "builtin_gpu".into(),
                title: "This game ran on the built-in graphics chip".into(),
                why: vec![format!(
                    "The last time {} ran, it drew on {} instead of your graphics card. That's much slower and can cause stutter or crashes.",
                    ev.game_name,
                    l.gpu.as_deref().unwrap_or("the built-in chip")
                )],
                steps: vec![
                    "Make sure \"Use the graphics card\" is on for this game in CachyPlay (it is unless you turned it off).".into(),
                    "Look in the game's own graphics settings for a \"Display adapter\" or \"GPU\" option and pick your graphics card.".into(),
                    "If your monitor is plugged into the motherboard, plug it into the graphics card.".into(),
                ],
                priority: 4,
                confidence: Confidence::Likely,
                ..Default::default()
            });
        }
    }

    // 10. Settings that games running fine here use.
    if trouble_here {
        let mine: Vec<String> = crate::insights::env_settings(&ev.user_options)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        for w in &ev.working {
            let envs: Vec<(String, String)> = crate::insights::env_settings(&w.launch_options)
                .into_iter()
                .filter(|(k, _)| {
                    crate::fixes::fix_env_allowed(k)
                        && !crate::fixes::only_shows(k)
                        && !mine.contains(k)
                })
                .collect();
            if envs.is_empty() {
                continue;
            }
            let pairs: Vec<(&str, &str)> =
                envs.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            let id = format!("copy_{}", w.app_id);
            out.push(Suggestion {
                id: id.clone(),
                title: format!("Use the settings {} runs with", w.name),
                why: vec![
                    format!(
                        "{} ran {} recently without problems.",
                        w.name,
                        history::duration_text(crate::clock::mins(w.minutes))
                    ),
                    format!(
                        "It starts with: {}",
                        envs.iter()
                            .map(|(k, v)| format!("{k}={v}"))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                ],
                fix: Some(fix(
                    &id,
                    &format!("Settings from {}", w.name),
                    &pairs,
                    &[],
                    false,
                )),
                status: ev.status_of(&id),
                priority: 32,
                confidence: Confidence::Unsure,
                ..Default::default()
            });
            break;
        }
    }

    // How sure each rule is, unless the rule set it itself.
    for s in out.iter_mut() {
        s.confidence = match s.id.as_str() {
            "game_update" | "launch_options_order" | "install_runtime" => Confidence::Likely,
            "disable_vulkan_layers" if several => Confidence::Likely,
            "driver_rollback" if s.priority >= 50 => Confidence::Unsure,
            "gpu_stock_clocks" | "capture_proton_log" => Confidence::Unsure,
            _ => s.confidence,
        };
    }
    // Ask "Did it work?" for fixes the game has been played with since and nobody answered for.
    for s in out.iter_mut() {
        let Some(f) = ev.fixes.fixes.iter().find(|f| f.id == s.id) else {
            continue;
        };
        if f.verdict.is_some() || f.temporary {
            continue;
        }
        let applied = crate::clock::wall(&f.applied_at);
        let played_since = ev
            .launches
            .iter()
            .any(|l| l.started_at > f.applied_at && !l.running)
            || applied.is_some_and(|t| {
                ev.sessions
                    .iter()
                    .any(|x| x.app_id == ev.app_id && x.start > t && x.end.is_some())
            });
        s.ask_verdict = played_since;
    }

    // The forced graphics mode broke the game's renderer: rule that fix out for this game.
    if let Some(u) = &ev.unity {
        if let (Some(why), Some(mode)) = (&u.mode_broken, &u.graphics) {
            let id = if mode.contains("12") {
                "unity_d3d12"
            } else if mode.contains("Vulkan") {
                "unity_vulkan"
            } else {
                ""
            };
            if let Some(s) = out.iter_mut().find(|s| s.id == id) {
                s.status = Status::DidntHelp;
                s.why.insert(0, why.clone());
            }
        }
    }
    // Ruled out earlier for this game (crashed, black screen, or undone because it made things
    // worse): say why, struck through, with "Try again".
    for s in out.iter_mut() {
        if let Some(t) = ev.tries.ruled_out(&s.id) {
            let when = t
                .off()
                .or(t.on())
                .map(|d| d.strftime("%b %-d").to_string())
                .unwrap_or_default();
            let why = format!(
                "Ruled out for this game ({when}): {}",
                t.ruled_out.clone().unwrap_or_default()
            );
            if !s.why.contains(&why) {
                s.why.insert(0, why);
            }
            s.status = Status::DidntHelp;
            s.try_again = true;
        }
    }
    crate::triage::extra_rules(ev, &mut out, &crate::pccheck::Root::system());
    crate::triage::mark_steam_tries(ev, &mut out);
    for s in out.iter_mut() {
        if let Some((game, _, why)) = ev.worked_elsewhere.iter().find(|(_, id, _)| *id == s.id) {
            if s.status != Status::DidntHelp {
                s.why.push(format!("A similar game was fixed by this: {game} ({why}). It may not apply here: each game's build decides."));
                // Another game's success is a hint, never more than "Possible".
                if s.confidence == Confidence::Unsure {
                    s.confidence = Confidence::Possible;
                }
            }
        }
    }
    // Two or more similar games on this PC were fixed by the same graphics mode, and this one
    // hangs the same way: that's the first thing to try, before the driver.
    let hangs_here = game_events
        .iter()
        .any(|e| e.faults.iter().any(|f| f.xid == Some(109)));
    for s in out
        .iter_mut()
        .filter(|s| s.id == "unity_d3d12" || s.id == "unity_vulkan")
    {
        let fixed_by: Vec<&str> = ev
            .worked_elsewhere
            .iter()
            .filter(|(_, id, _)| *id == s.id)
            .map(|(g, _, _)| g.as_str())
            .collect();
        if hangs_here && !fixed_by.is_empty() && s.status != Status::DidntHelp {
            s.priority = 0;
            if fixed_by.len() >= 2 {
                s.confidence = Confidence::Likely;
            }
        }
    }
    crate::triage::adjust(ev, &mut out);
    // A game that has never had a problem gets no crash advice (other games' crashes aren't its
    // problem), only a heads-up when similar games here needed a fix.
    let untroubled = trouble.is_none()
        && game_events.is_empty()
        && failed_launches == 0
        && ev.fixes.fixes.is_empty()
        && ev.tries.tries.is_empty()
        && ev.switched_tool.is_none()
        && ev.log_findings.is_empty();
    if untroubled {
        out.retain(|s| s.heads_up);
    }
    // A game running its Linux version doesn't go through Proton: no Proton switches, Proton logs,
    // Windows runtimes, Direct3D or DXVK/vkd3d settings.
    if ev.native_linux.is_some() {
        const PROTON_ONLY: [&str; 6] = [
            "compat_tool",
            "proton_missing",
            "capture_proton_log",
            "install_runtime",
            "unity_d3d12",
            "nvidia_raw_access_chains",
        ];
        out.retain(|s| !PROTON_ONLY.contains(&s.id.as_str()));
    }
    // It works on its Proton with nothing added: nothing to add or switch. What's already on stays
    // listed, and so does what the game's own launch options or a recording point at.
    if out.iter().any(|s| s.status == Status::New) && super::proton::needs_nothing(ev) {
        const STILL: [&str; 3] = ["proton_missing", "launch_options_order", "frame_cap"];
        out.retain(|s| {
            s.status != Status::New
                || STILL.contains(&s.id.as_str())
                || !(s.fix.is_some() || s.switch_tool.is_some() || s.heads_up || s.big_step)
        });
    }
    out.sort_by_key(|s| (s.big_step, s.priority));
    out
}

/// Settings (`NAME=value`) after the game, or game options (`-flag`) before it. Returns the
/// misplaced words and the corrected launch options.
pub fn misplaced_launch_options(options: &str) -> Option<(Vec<String>, String)> {
    let is_env = |w: &str| {
        let mut parts = w.splitn(2, '=');
        let name = parts.next().unwrap_or("");
        parts.next().is_some()
            && !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
            && name.chars().next().is_some_and(|c| !c.is_ascii_digit())
    };
    let words: Vec<&str> = options.split_whitespace().collect();
    if words.is_empty() {
        return None;
    }
    let cmd = words.iter().position(|w| *w == "%command%");
    let (before, after): (Vec<&str>, Vec<&str>) = match cmd {
        Some(i) => (words[..i].to_vec(), words[i + 1..].to_vec()),
        // Without %command%, Steam adds everything after the game.
        None => (vec![], words.clone()),
    };
    let late_env: Vec<&str> = after.iter().copied().filter(|w| is_env(w)).collect();
    // Game options before the program that starts the game ("-dx11 gamemoderun %command%").
    let early_args: Vec<&str> = if before.iter().any(|w| !w.starts_with('-') && !is_env(w)) {
        before
            .iter()
            .copied()
            .filter(|w| w.starts_with('-'))
            .collect()
    } else {
        vec![]
    };
    if late_env.is_empty() && early_args.is_empty() {
        return None;
    }
    let mut fixed: Vec<&str> = late_env.clone();
    fixed.extend(before.iter().copied().filter(|w| !early_args.contains(w)));
    fixed.push("%command%");
    fixed.extend(after.iter().copied().filter(|w| !late_env.contains(w)));
    fixed.extend(early_args.iter().copied());
    let bad = late_env
        .iter()
        .chain(early_args.iter())
        .map(|w| w.to_string())
        .collect();
    Some((bad, fixed.join(" ")))
}

/// "620.85.02" from "620.85.02-1".
fn base_version(v: &str) -> &str {
    v.rsplit_once('-').map_or(v, |(a, _)| a)
}

/// How the Xid 109 advice was checked, and against which drivers: it goes out of date.
fn xid109_checked(ev: &Evidence) -> String {
    /// Drivers players still reported the hang on when this was checked.
    const HANGS: [&str; 4] = ["595", "610.43.02", "615.71.09", "620.85.02"];
    /// One player's test: this one ran for over an hour where 620.85.02 hung.
    const STEADIER: &str = "580.196.07";
    let mut s = crate::knownfixes::checked_line(crate::clock::at(2026, 12, 27, 0, 0, 0), ev.now());
    s.push_str(&format!(
        " Players still reported this hang on drivers {}. One player's test found {STEADIER} steady where 620.85.02 hung; another's, on an RTX 3060, found it made no difference.",
        HANGS.join(", ")
    ));
    if let Some(d) = &ev.nvidia_driver {
        s.push_str(&if HANGS
            .iter()
            .any(|h| d == h || d.starts_with(&format!("{h}.")))
        {
            format!(" Yours is {d}, one of those.")
        } else {
            format!(" Yours is {d}.")
        });
    }
    s
}
