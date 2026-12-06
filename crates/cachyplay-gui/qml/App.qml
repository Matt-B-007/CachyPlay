// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import CachyPlay

// What the window knows and what its buttons do. Screens read from here and call these
// functions; every change bumps `rev`, which screens bind to so they redraw.
QtObject {
    id: app

    /* ---------- state ---------- */
    property int rev: 0
    property var overview: null
    property var live: null
    property var settings: ({})
    property var info: ({})
    property bool hour12: false
    property var detail: null
    property string selected: ""
    property string tab: "overview"
    property string query: ""
    property bool busy: false
    property var update: null
    property var pcCheck: null
    property var lastCrash: null
    property var insights: ({})
    property var insightsAt: ({})
    property var protondb: ({})
    property var openRuns: ({})
    property var runNoticed: ({})
    property var homeLoading: ({})
    property bool skipFirstRun: false
    property bool otherOpen: false
    property string homeFilter: "all"
    property int hiddenNotices: 0
    property bool pendingRefresh: false
    property bool loadingGame: false
    // The window, for dialogs and messages (set by Main.qml).
    property var ui: null

    function touch() { rev++ }

    /* The same list or object back when nothing in it changed, so a list on screen keeps its
       items (and with them keyboard focus, opened notes and where the page is scrolled) instead of
       being built again after every update. `owner` is the item showing it, `key` tells apart two
       lists in one item. */
    // Keyed by the item's own name ("QQuickColumnLayout(0x55…)") and the key. A key that's reused
    // later by another item only ever hands back a list with exactly the same contents.
    // (Changed in place only: assigning to a property inside a binding would make it loop.)
    readonly property var keepCache: ({ entries: {}, count: 0 })
    function keep(owner, key, value) {
        if (!owner) return value
        let json
        try { json = JSON.stringify(value) } catch (e) { return value }
        const c = keepCache
        const k = String(owner) + "|" + key
        const before = c.entries[k]
        if (before && before.json === json) return before.value
        if (!before && ++c.count > 4000) { c.entries = {}; c.count = 0 }
        c.entries[k] = { json: json, value: value }
        return value
    }
    function toast(text, kind, action) { if (ui) ui.toast(String(text), kind || "info", action || null) }
    function fail(e) { toast(String(e), "error") }
    function forget(appId) { delete insights[appId] }

    /* ---------- talking to CachyPlay ---------- */
    property int nextId: 1
    property var pending: ({})
    property Connections answers: Connections {
        target: Backend
        function onAnswered(id, ok, data) {
            const p = app.pending[id]
            if (!p) return
            delete app.pending[id]
            let value = null
            try { value = JSON.parse(data) } catch (e) { value = data }
            if (ok) p.resolve(value)
            else p.reject(value)
        }
        function onHappened(name, data) {
            let value = null
            try { value = JSON.parse(data) } catch (e) { value = null }
            if (name === "live") app.onLive(value)
            else if (app.ui) app.ui.happened(name, value)
        }
    }

    /* Run a command in the background: a promise of its answer. */
    function call(name, args) {
        return new Promise(function (resolve, reject) {
            const id = app.nextId++
            app.pending[id] = { resolve: resolve, reject: reject }
            Backend.call(id, name, JSON.stringify(args || {}))
        })
    }

    /* A quick command answered at once (settings, app info). */
    function now(name, args) {
        const r = JSON.parse(Backend.now(name, JSON.stringify(args || {})))
        if (!r.ok) throw r.data
        return r.data
    }

    /* ---------- loading ---------- */
    function load() {
        const before = {}
        for (const g of (overview && overview.games) || []) before[g.app_id] = g.stage || ""
        // Games that had no cover art get looked at again (Steam may have fetched it since).
        for (const id in covers) covers[id].then(f => { if (!f) delete covers[id] })
        return call("overview").catch(function (e) {
            return { version: "", games: [], steam: null, steam_error: String(e), installed_cli: null, system_crashes: null, system: {} }
        }).then(function (o) {
            overview = o
            noticeConfirmed(before)
            if (settings.auto_on_new) {
                call("auto_enable_new").then(function (names) {
                    if (names.length) {
                        toast("CachyPlay is on for " + names.join(", ") + ": new " + (names.length === 1 ? "game" : "games") + ".", "success")
                        load()
                    }
                }).catch(function () {})
            }
            if (selected && !o.games.some(g => g.app_id === selected)) { selected = ""; detail = null }
            touch()
            if (selected) return showGame(selected, true)
        })
    }

    /* A fix that has just been confirmed (testing → works): say so, here and on the desktop. */
    function noticeConfirmed(before) {
        for (const g of overview.games) {
            const was = before[g.app_id]
            if (was && was.startsWith("Testing a fix") && (g.stage || "").startsWith("Works with a fix")) {
                const msg = g.name + ": the fix is confirmed. Nothing more to check."
                toast(msg, "success")
                call("desktop_notice", { title: "Fix confirmed", body: msg }).catch(function () {})
            }
        }
    }

    function showGame(appId, keep) {
        const switching = selected !== appId
        selected = appId
        if (switching) { detail = null; loadingGame = true; touch() }
        return call("game_detail", { app_id: appId }).then(function (d) {
            if (selected !== appId) return
            detail = d
            loadingGame = false
            touch()
            return call("game_insights", { app_id: appId }).then(function (ins) {
                insights[appId] = ins
            }, function (e) {
                insights[appId] = { suggestions: [], summary: null, error: String(e) }
            }).then(function () {
                insightsAt[appId] = Date.now()
                touch()
                if (settings.protondb && !(appId in protondb)) {
                    protondb[appId] = null
                    call("protondb_rating", { app_id: appId }).then(function (r) { protondb[appId] = r; touch() }).catch(function () {})
                }
            })
        }, function (e) {
            loadingGame = false
            detail = { error: String(e) }
            touch()
        })
    }

    function openGame(appId) {
        tab = "overview"
        if (ui) ui.showGames()
        showGame(appId)
    }

    function goHome() {
        selected = ""
        detail = null
        touch()
    }

    /* Next steps for the Library's cards come from each game's insights. */
    function wantInsights(appId) {
        if (insights[appId] || homeLoading[appId]) return
        homeLoading[appId] = true
        call("game_insights", { app_id: appId }).then(function (ins) {
            insights[appId] = ins
            insightsAt[appId] = Date.now()
            touch()
        }).catch(function () {}).then(function () { delete homeLoading[appId] })
    }

    /* Cover art: Steam's picture for the game, read once ("" when there's none). */
    property var covers: ({})
    function coverFile(appId) {
        if (!(appId in covers)) covers[appId] = call("cover_file", { app_id: appId }).then(f => f || "", () => "")
        return covers[appId]
    }

    /* Games without cover art get one of CachyPlay's rendered covers, always the same one. */
    function renderedCover(appId) {
        let h = 0
        for (let i = 0; i < appId.length; i++) h = (h * 31 + appId.charCodeAt(i)) >>> 0
        return "qrc:/cachyplay/renders/cover-" + (Colors.dark ? "dark" : "light") + "-" + (h % 6) + ".jpg"
    }

    /* ---------- facts about games ---------- */
    function games() { return (overview && overview.games) || [] }
    function gameById(appId) { return games().find(g => g.app_id === appId) || null }
    function matches(g) { return !query || g.name.toLowerCase().indexOf(query) >= 0 }

    function editBlocked() {
        const o = overview
        if (!o) return ""
        if (!o.steam) return o.steam_error || "Steam wasn't found."
        return o.steam.blocked_reason || ""
    }

    // Old crashes don't put a game that now works (green) or is testing a fix (amber) back on top.
    function needsAttention(g) {
        return g.light === "red" || ((g.gpu_crashes > 0 || g.last_failed) && ["yellow", "green"].indexOf(g.light) < 0)
    }

    /* Needs you, Testing a fix, Working, Started not sure yet, Other games (not played yet). */
    function railGroup(g) {
        if (needsAttention(g)) return 0
        if (g.light === "yellow") return 1
        if (g.light === "green") return 2
        if (g.played) return 3
        return 4
    }

    function railGroups(list) {
        const by = [[], [], [], [], []]
        for (const g of list) by[railGroup(g)].push(g)
        by[0].sort((a, b) => b.gpu_crashes - a.gpu_crashes)
        const recent = (a, b) => (b.last_played || 0) - (a.last_played || 0) || a.name.localeCompare(b.name)
        by[2].sort(recent)
        by[3].sort(recent)
        by[4].sort((a, b) => (b.installed_at || 0) - (a.installed_at || 0) || a.name.localeCompare(b.name))
        return [["Needs you", "attention", by[0]], ["Testing a fix", "testing", by[1]], ["Working", "working", by[2]],
                ["Started, not sure yet", "unsure", by[3]], ["Other games", "", by[4]]]
    }

    function insightsFor(appId) { return insights[appId] }
    function suggestionsFor(appId) { const i = insights[appId]; return i ? i.suggestions : undefined }
    function progressOf(appId) { const i = insights[appId]; return i ? i.progress : null }
    function testingStage(p) { return !!p && (p.stage === "testing" || p.stage === "seems_to_work") }

    /* Seconds into the current start, counted on from when the insights were read, or -1. */
    function livePlaying(appId) {
        void minute
        const p = progressOf(appId)
        if (!p || p.playing_secs === null || p.playing_secs === undefined) return -1
        const read = insightsAt[appId] || Date.now()
        return p.playing_secs + Math.floor((Date.now() - read) / 1000)
    }

    function isWorking(appId) {
        const p = progressOf(appId)
        return !!p && (p.stage === "works_with_fix" || p.stage === "runs_fine")
    }

    function canQueueNow() {
        const st = overview && overview.steam
        return !!(st && st.can_queue && st.blocked_reason)
    }

    /* Set to CachyPlay in Steam's Compatibility menu: CachyPlay picks the Proton, so switching
       never waits for Steam. */
    function viaTool(appId) { const g = gameById(appId); return !!(g && g.via_compat_tool) }
    function fromOtherLauncher(appId) { return /^(heroic|lutris)-/.test(appId) }

    /* The status words, with how far testing has got ("Testing a fix · 1 of 3"). */
    function stageLabel(appId) {
        const p = progressOf(appId)
        if (!p) return ""
        if (p.playing_secs !== null && p.playing_secs !== undefined && !Words.stageLabelText[p.stage]) return "Playing now"
        if (testingStage(p)) return "Testing a fix · " + Math.min(p.clean_runs, 3) + " of 3"
        if (p.stage === "not_working" && p.broke_after) return "Stopped working after a driver update"
        return Words.stageLabelText[p.stage] || ""
    }

    function stageLight(appId, light) {
        const p = progressOf(appId)
        return (p && Words.stageLightOf[p.stage]) || light
    }

    function runsOf(ins) { return ((ins && ins.timeline) || []).filter(it => it.kind === "run") }

    /* "Last start Nov 25 · proton-cachyos-slr · 7 crashes in 9 starts" */
    function headFacts(d, ins) {
        const runs = runsOf(ins)
        const out = []
        const p = ins.progress
        if (runs.length) {
            out.push("Last start " + Words.shortDay(runs[0].start))
            if (runs[0].tool) out.push(runs[0].tool)
            const bad = runs.filter(r => r.outcome === "crash" || r.outcome === "problem").length
            if (p && p.stage === "works_with_fix") out.push(Words.plural(p.clean_runs, "clean run") + " with the fix")
            else if (bad) out.push(Words.plural(bad, "crash", "crashes") + " in " + Words.plural(runs.length, "start"))
            else out.push(Words.plural(runs.length, "start") + ", no crashes")
        } else if (d.summary.enabled) {
            out.push("No starts yet")
        }
        return out.join(" · ")
    }

    /* "GE-Proton11-12, Direct3D 12": what the game runs on. */
    function setupLine(ins) {
        const tool = ins.this_setup && ins.this_setup.tool
        return [tool, ins.this_graphics].filter(Boolean).join(", ")
    }

    /* Something is wrong or being tested. */
    function needsFixing(appId) {
        const ins = insights[appId]
        const p = ins && ins.progress
        if (p && ["not_working", "testing", "seems_to_work"].indexOf(p.stage) >= 0) return true
        return !!(ins && ins.summary && ins.summary.light === "red")
    }

    /* Broken and not being tested: the brief with its one main action leads. */
    function needsAction(ins) {
        const p = ins.progress
        if (p && ["testing", "seems_to_work", "works_with_fix"].indexOf(p.stage) >= 0) return false
        return ins.summary.light === "red" || ins.summary.light === "yellow" || (p && p.stage === "not_working")
    }

    /* Where a working fix lives (Steam, CachyPlay or both), or null. */
    function fixHome(d, ins) {
        const p = ins && ins.progress
        if (!p) return d.fix_home
        if (p.steam_fix) return { by_cachyplay: false, in_steam: true, can_undo: false, launch_options: "", typed: p.steam_fix }
        if (p.fix_label && p.fix_label.startsWith("Switch to ")) return null
        return d.fix_home
    }

    /* ---------- notices ---------- */
    /* App-wide notices: behind the Notices button on every page, and in full on Library. Each is
       { id, key, kind: info|warn|bad, title, text, actions: [{label, run, primary}], noticeOnly,
       dismiss }. Dismissed ones stay hidden until what they're about changes (the key). */
    function banners() {
        void rev
        const o = overview
        if (!o) return []
        const out = []
        const add = (b) => { b.dismiss = b.dismiss !== false; out.push(b) }
        if (!o.installed_cli) {
            add({ id: "install", key: "1", kind: "info", title: "Install CachyPlay before turning games on",
                  text: "Steam needs to find CachyPlay in a fixed place, not in your Downloads folder.",
                  actions: [{ label: "Install", primary: true, run: installSelf }] })
        }
        if (!o.steam) {
            add({ id: "no-steam", key: o.steam_error || "", kind: "bad", title: "Steam wasn't found",
                  text: o.steam_error || "Install Steam and log in once.", actions: [] })
        } else if (o.steam.blocked_reason) {
            const waiting = (live && live.waiting) || []
            if (o.steam.kind === "flatpak" || !o.steam.running) {
                add({ id: "steam-blocked", key: o.steam.blocked_reason, kind: o.steam.kind === "flatpak" ? "bad" : "warn",
                      title: o.steam.kind === "flatpak" ? "Flatpak Steam" : "Read-only for now", text: o.steam.blocked_reason, actions: [] })
            } else if (waiting.length && o.steam.can_queue) {
                add({ id: "waiting", key: JSON.stringify(waiting), kind: "warn",
                      title: (waiting.length === 1 ? "1 change is" : waiting.length + " changes are") + " waiting for Steam to close.",
                      text: "", tip: o.steam.blocked_reason,
                      actions: [{ label: "Apply now (restarts Steam)", primary: true, run: applyNow,
                                  tip: "Closes Steam, makes the changes, and opens Steam again" },
                                { label: "Close Steam for me", run: closeSteam }] })
            }
        }
        const problems = (pcCheck || []).filter(c => c.level === "bad")
        if (problems.length) {
            add({ id: "pc-check", key: problems.map(c => c.title).sort().join("|"), kind: "bad",
                  title: problems.length === 1 ? problems[0].title : "The PC check found " + problems.length + " problems",
                  text: problems.length === 1 ? problems[0].detail : problems.map(c => c.title).join(", ") + ".",
                  actions: [{ label: "See how to fix", run: function () { ui.openSettings("pc") } }] })
        }
        if (lastCrash) {
            add({ id: "", key: "", kind: "warn", dismiss: false, title: "CachyPlay closed unexpectedly last time",
                  text: lastCrash.details ? "A crash report was saved. Sending it helps fix the problem."
                                          : "It may have been closed by the system or a power cut. A bug report helps if it keeps happening.",
                  actions: [{ label: "Report", run: function () {
                                const c = lastCrash
                                dismissCrash()
                                ui.openReport({ problem: "CachyPlay closed unexpectedly." + (c && c.details ? "" : " (No crash trace: it may have been closed by the system.)") })
                            } },
                            { label: "Dismiss", run: dismissCrash }] })
        }
        // Games that work again don't count any more; with fewer than two left there's no pattern.
        const sc = o.system_crashes
        const fixed = {}
        for (const g of o.games) if (g.light === "green") fixed[g.name] = true
        const still = sc ? sc.programs.filter(n => !fixed[n]) : []
        if (sc && still.length >= 2) {
            add({ id: "driver-crashes", key: sc.crashes + ":" + still.join("|"), kind: "warn", noticeOnly: true,
                  title: still.length === sc.programs.length ? sc.crashes + " graphics driver crashes in " + still.length + " different games"
                                                             : "Graphics driver crashes in " + still.length + " different games",
                  text: still.join(", ") + ". When several games crash the same way, the cause is usually the driver or an add-on every game loads, not the games.",
                  actions: [] })
        }
        // A game set to a Proton that's gone: Steam can't start it with it.
        for (const m of o.missing_protons || []) {
            const mm = m
            add({ id: "missing:" + m.app_id, key: m.tool, kind: "warn", title: m.tool + " isn't installed any more",
                  text: m.game + " is set to it in Steam, so Steam can't start it with it." + (m.replacement ? " " + m.replacement.display + " is the closest one you have." : ""),
                  actions: [m.replacement
                      ? { label: canQueueNow() && !viaTool(m.app_id) ? "Switch to " + m.replacement.display + " when Steam closes" : "Switch to " + m.replacement.display,
                          run: function () { compatAction("switch_compat_tool", { app_id: mm.app_id, name: mm.replacement.name }) } }
                      : { label: "Open the game", run: function () { openGame(mm.app_id) } }] })
        }
        // A new GE-Proton: it doesn't update itself, and nobody opens ProtonUp-Qt every day.
        const ge = o.ge_news
        if (ge) {
            add({ id: "ge-proton", key: ge.latest, kind: "info", noticeOnly: true, title: ge.latest + " is out",
                  text: "You have " + ge.installed + ". Install it with ProtonUp-Qt (sudo pacman -S protonup-qt) and restart Steam. Games that work keep the Proton they're on.",
                  actions: [{ label: "What's new", run: function () { openUrl(ge.url) } }] })
        }
        const dismissed = o.dismissed || {}
        const shown = out.filter(b => !b.id || dismissed[b.id] !== b.key)
        hiddenNotices = out.length - shown.length
        return shown
    }

    function dismissNotice(id, key) {
        call("dismiss_notice", { id: id, key: key }).then(function () {
            const d = Object.assign({}, overview.dismissed || {})
            d[id] = key
            overview.dismissed = d
            touch()
        }, fail)
    }

    function showDismissedNotices() {
        return call("show_dismissed_notices").then(function () {
            overview.dismissed = {}
            touch()
        }, fail)
    }

    function dismissCrash() {
        lastCrash = null
        call("dismiss_crash").catch(function () {})
        touch()
    }

    /* ---------- actions ---------- */
    function afterChange(appId) {
        if (appId) forget(appId)
        return load()
    }

    /* Changing two things before the next start hides which one helped: ask first. */
    function okToStack(appId) {
        const ins = insights[appId]
        const changed = (ins && ins.changed_since_start) || []
        if (!changed.length) return Promise.resolve(true)
        return ui.confirm("Change another thing before testing?",
            "You already changed " + changed.join(", ") + " since the game last started. Changing two things at once means you won't know which one helped. Start the game once first to test it, or apply anyway.",
            "Apply anyway")
    }

    function applyFix(appId, id) {
        return okToStack(appId).then(function (ok) {
            if (!ok) return
            busy = true
            touch()
            return call("apply_fix", { app_id: appId, id: id }).then(m => toast(m, "success"), fail)
                .then(function () { busy = false; return afterChange(appId) })
        })
    }

    function compatAction(cmd, args) {
        const go = function () {
            let p
            if (canQueueNow() && !viaTool(args.app_id)) {
                const action = cmd === "undo_compat_tool" ? { action: "undo_tool", app_id: args.app_id }
                                                          : { action: "switch_tool", app_id: args.app_id, tool: args.name }
                p = call("queue_action", { action: action }).then(m => toast(m, "success", { label: "Apply now", run: applyNow }), fail)
            } else {
                p = call(cmd, args).then(m => toast(m, "success"), fail)
            }
            return p.then(() => afterChange(args.app_id))
        }
        if (cmd !== "switch_compat_tool") return go()
        return okToStack(args.app_id).then(function (ok) {
            if (!ok) return
            // Back to a Proton the game already crashed on: say so before switching.
            const crashed = ((insights[args.app_id] || {}).crashed_protons || []).find(c => c[0] === args.name)
            if (!crashed) return go()
            const g = gameById(args.app_id)
            return ui.confirm("Switch to a Proton it crashed on?",
                Words.possessives((g ? g.name : "This game") + " already crashed on " + args.name + " " + Words.times(crashed[1]) + ", so it's unlikely to help. Switch anyway?"),
                "Switch anyway").then(ok2 => ok2 ? go() : null)
        })
    }

    function fixIt(appId) {
        busy = true
        touch()
        return call("fix_it", { app_id: appId }).then(m => toast(m, "success"), fail)
            .then(function () { busy = false; return afterChange(appId) })
    }

    function setVerdict(appId, id, worked) {
        return call("set_verdict", { app_id: appId, id: id, worked: worked }).then(m => toast(m, "success"), fail)
            .then(() => afterChange(appId))
    }

    function prefixAction(cmd, appId, name, size) {
        let ask = Promise.resolve(true)
        if (cmd === "delete_kept_prefixes") {
            ask = ui.confirm(Words.possessives("Delete the old copies of " + name + "'s Windows files?"),
                "This frees " + (size || "their space") + ", but Undo reset won't be possible any more. Saves kept only in those copies are deleted too. The game's current files aren't touched.",
                "Delete")
        } else if (cmd === "reset_prefix") {
            ask = ui.confirm(Words.possessives("Reset " + name + "'s Windows files?"),
                "They're set aside, not deleted, and Undo puts them back. The game's first start afterwards takes a little longer while Steam sets things up again.",
                "Reset")
        }
        return ask.then(function (ok) {
            if (!ok) return
            let p
            if (cmd === "reset_prefix" && canQueueNow()) {
                p = call("queue_action", { action: { action: "reset_prefix", app_id: appId } })
                    .then(m => toast(m, "success", { label: "Apply now", run: applyNow }))
            } else if (cmd === "reset_prefix") {
                p = call(cmd, { app_id: appId }).then(m => toast(m, "success", { label: "Undo", run: () => prefixAction("undo_prefix_reset", appId, name) }))
            } else {
                p = call(cmd, { app_id: appId }).then(m => toast(m, "success"))
            }
            return p.catch(fail).then(() => afterChange(appId))
        })
    }

    function openUrl(url) { return call("open_url", { url: url }).catch(fail) }
    function openFolder(path) { return call("open_folder", { path: path }).catch(fail) }

    function setEnabled(appId, on) {
        busy = true
        touch()
        let p
        if (canQueueNow() && !fromOtherLauncher(appId)) {
            p = call("queue_action", { action: { action: on ? "enable" : "disable", app_id: appId } })
                .then(m => toast(m, "success", { label: "Apply now", run: applyNow }))
        } else {
            p = call("set_enabled", { app_id: appId, enabled: on })
                .then(m => toast(m, "success", on ? null : { label: "Undo", run: () => setEnabled(appId, true) }))
        }
        return p.catch(fail).then(function () { busy = false; return load() })
    }

    /* "Keep this fix in Steam" (keep = true) and its Undo. Waits for Steam to close if it's open. */
    function keepInSteam(appId, keep) {
        busy = true
        touch()
        let p
        if (canQueueNow()) {
            p = call("queue_action", { action: { action: keep ? "keep_in_steam" : "undo_keep_in_steam", app_id: appId } })
                .then(m => toast(m, "success", { label: "Apply now", run: applyNow }))
        } else {
            p = call(keep ? "keep_in_steam" : "undo_keep_in_steam", { app_id: appId })
                .then(m => toast(m, "success", keep ? { label: "Undo", run: () => keepInSteam(appId, false) } : null))
        }
        return p.catch(fail).then(function () { busy = false; return afterChange(appId) })
    }

    function cancelWaiting(appId) { return call("cancel_waiting", { app_id: appId }).catch(fail).then(() => load()) }
    function closeSteam() { return call("close_steam").then(m => toast(m), fail) }
    function openSteam() { return call("open_steam").then(m => toast(m), fail) }

    /* "Apply now (restarts Steam)": every waiting change in one restart. Not while a game runs (it
       would close); a download only pauses, so that's a question, not a stop. */
    function applyNow() {
        return call("steam_busy").catch(() => ({ playing: null, downloading: false })).then(function (b) {
            if (b.playing) {
                toast(b.playing + " is running. Quit it first: restarting Steam would close it.", "warning")
                return
            }
            const ask = b.downloading
                ? ui.confirm("Restart Steam now?", "Steam is downloading or has downloads paused. They stop while Steam restarts and carry on after it opens again.", "Restart Steam")
                : Promise.resolve(true)
            return ask.then(ok => ok ? call("apply_now").then(m => toast(m), fail) : null)
        })
    }

    function setRecording(appId, mode) {
        return call("set_recording", { app_id: appId, mode: mode }).then(function () {
            toast(mode === "off" ? "Recording stopped." : mode === "every" ? "Every start will be recorded." : "The next start will be recorded.")
        }, e => toast("Couldn't change recording: " + e, "error")).then(() => afterChange(appId))
    }

    function setRunNote(appId, start, kind, online) {
        return call("set_run_note", { app_id: appId, start: start, kind: kind, online: online === undefined ? null : online })
            .catch(fail).then(() => afterChange(appId))
    }

    /* What you saw in one start, in your words. */
    function setRunSaid(appId, start, said) {
        return call("set_run_said", { app_id: appId, start: start, said: said }).catch(fail).then(() => afterChange(appId))
    }

    /* A change you made yourself, outside CachyPlay. */
    function addMyChange(appId, text) {
        return call("add_my_change", { app_id: appId, text: text }).catch(fail).then(() => afterChange(appId))
    }
    function removeMyChange(appId, at) {
        return call("remove_my_change", { app_id: appId, at: at }).catch(fail).then(() => afterChange(appId))
    }

    function setOnlineOnly(appId, on) {
        return call("set_online_only", { app_id: appId, on: on }).catch(fail).then(() => afterChange(appId))
    }

    /* Resets offer Undo straight away in their message. */
    function simpleAction(cmd, appId) {
        const undo = ({ reset_shader_cache: "undo_shader_cache" })[cmd]
        return call(cmd, { app_id: appId })
            .then(m => toast(m, "success", undo ? { label: "Undo", run: () => simpleAction(undo, appId) } : null), fail)
            .then(() => afterChange(appId))
    }

    function resetShaderCache(appId) {
        return okToStack(appId).then(function (ok) {
            if (!ok) return
            return ui.confirm("Start the shader cache fresh?",
                "The current cache is moved aside, not deleted. Close the game first. The first start afterwards stutters a little while shaders rebuild.",
                "Reset cache").then(ok2 => ok2 ? simpleAction("reset_shader_cache", appId) : null)
        })
    }

    function setYourSettings(appId, text, before) {
        const ask = text.trim() && text.trim() !== (before || "") ? okToStack(appId) : Promise.resolve(true)
        return ask.then(function (ok) {
            if (!ok) return
            return call("set_your_settings", { app_id: appId, text: text }).then(m => toast(m, "success"), fail)
                .then(() => afterChange(appId))
        })
    }

    function busyCall(cmd, args) {
        busy = true
        touch()
        return call(cmd, args).then(m => toast(m, "success"), fail).then(function () { busy = false; return load() })
    }

    function setPreferCard(appId, on) { return busyCall("set_prefer_card", { app_id: appId, on: on }) }
    function setObs(appId, on) { return busyCall("set_obs_capture", { app_id: appId, on: on }) }
    function setDisplay(appId, display) {
        return call("set_display", { app_id: appId, display: display }).then(m => toast(m, "success"), fail).then(() => load())
    }
    function backupSaves(appId) { return busyCall("backup_saves", { app_id: appId }) }
    function restoreSaves(appId, name, b) {
        return ui.confirm("Restore these saves?",
            Words.possessives("The saves from " + Words.dateTime(b.created) + " go back into " + name + "'s Windows files, replacing those files there now. What's there now is backed up first. Close the game before restoring."),
            "Restore").then(ok => ok ? busyCall("restore_saves", { app_id: appId, file: b.file }) : null)
    }

    function undoChange(appId, item) {
        let ask = Promise.resolve("go")
        // A fix that proved itself: ask before undoing it.
        if (!item.temporary && item.clean_runs > 0) {
            const runs = Words.plural(item.clean_runs, "clean run")
            ask = ui.choose("Keep \"" + item.label + "\"?", "This was in place for " + runs + "." + (item.caution ? " " + item.caution : "") + " Undo it anyway?",
                            [["undo", "Undo anyway", "danger"]], "Keep it")
        }
        return ask.then(function (go) {
            if (!go) return
            const why = item.temporary ? Promise.resolve("testing")
                : ui.choose("Undo \"" + item.label + "\"?", "Why? \"Didn't help\" and \"Made things worse\" cross it off for this game so it isn't suggested again. Choose \"Made things worse\" only if the game got worse than before, such as crashing sooner. If it crashed with this on, it stays crossed off either way.", Words.undoReasons)
            return why.then(function (reason) {
                if (!reason) return
                return call("undo_change", { app_id: appId, id: item.id, reason: reason }).then(m => toast(m, "success"), fail)
                    .then(() => afterChange(appId))
            })
        })
    }

    function undoAll(appId, items) {
        const proven = items.filter(i => !i.temporary && i.clean_runs > 0)
        let ask = Promise.resolve("go")
        if (proven.length) {
            const caution = (proven.find(i => i.caution) || {}).caution
            ask = ui.choose("Keep what has worked?",
                proven.map(i => i.label).join(", ") + " " + (proven.length === 1 ? "was" : "were") + " in place for clean runs." + (caution ? " " + caution : "") + " Undo everything anyway?",
                [["undo", "Undo anyway", "danger"]], "Keep them")
        }
        return ask.then(function (go) {
            if (!go) return
            return ui.choose("Undo everything CachyPlay applies to this game?",
                items.length + " change" + (items.length === 1 ? "" : "s") + ": " + items.map(i => i.label).join(", ") + ". Why?", Words.undoReasons)
                .then(function (reason) {
                    if (!reason) return
                    let chain = Promise.resolve()
                    for (const item of items) {
                        const it = item
                        chain = chain.then(() => call("undo_change", { app_id: appId, id: it.id, reason: it.temporary ? "testing" : reason }).catch(fail))
                    }
                    return chain.then(function () {
                        toast("Everything is undone. The game starts plain next time.", "success")
                        return afterChange(appId)
                    })
                })
        })
    }

    function tryAgain(appId, id) {
        return call("try_again", { app_id: appId, id: id }).catch(fail).then(() => applyFix(appId, id))
    }

    function installSelf() { return call("install_self").then(m => toast(m, "success"), fail).then(() => load()) }

    /* ---------- the PC, updates and settings ---------- */
    function sortChecks(list) {
        const order = { bad: 0, warn: 1, info: 2, ok: 3 }
        return list.slice().sort((a, b) => order[a.level] - order[b.level])
    }

    function runPcCheck() {
        return call("pc_check").then(function (l) { pcCheck = l }, function (e) { pcCheck = []; fail(e) }).then(touch)
    }

    function deleteProtonLogs() {
        return ui.confirm("Delete the old Proton logs?",
            "They're Proton's detailed logs from earlier starts, in your home folder. Nothing else is touched, and games aren't affected. They can't be brought back.",
            "Delete them").then(function (ok) {
                if (!ok) return
                return call("delete_proton_logs").then(m => toast(m, "success"), fail).then(runPcCheck)
            })
    }

    property bool checkingUpdates: false
    function checkUpdates(silent) {
        checkingUpdates = !silent
        touch()
        return call("update_status", { force: !silent }).then(function (u) { update = u }, function (e) { update = { error: String(e) } })
            .then(function () { checkingUpdates = false; touch() })
    }

    function setChannel(channel) {
        return call("set_channel", { channel: channel }).catch(fail).then(() => checkUpdates(false))
    }

    function rollBack() {
        return ui.confirm("Go back to the previous version?", "CachyPlay will switch back to the version you had before the last update.", "Go back").then(function (ok) {
            if (!ok) return
            return call("roll_back").then(m => toast(m, "success", { label: "Restart now", run: () => call("restart_app") }), fail)
                .then(() => checkUpdates(true))
        })
    }

    function skipVersion(tag) {
        return call("skip_version", { tag: tag }).then(function () {
            if (tag) toast(tag + " won't be offered again. You'll hear about the next version.", "success",
                           { label: "Undo", run: () => call("skip_version", { tag: null }).then(() => checkUpdates(true)) })
        }, fail).then(() => checkUpdates(true))
    }

    function loadAppSettings() {
        try { settings = now("app_settings") } catch (e) { settings = {} }
        Backend.theme(settings.theme || "system")
        touch()
    }

    function setAppSetting(key, value) {
        return call("set_app_setting", { key: key, value: value }).then(function () {
            const s = Object.assign({}, settings)
            s[key] = value
            settings = s
            if (key === "theme") Backend.theme(value)
            if (key === "big_screen") toast("Big-screen mode takes effect when CachyPlay restarts.", "info", { label: "Restart now", run: () => call("restart_app") })
            if (key === "protondb" && value && selected) showGame(selected, true)
            touch()
        }, e => toast(String(e), "error", { label: "OK", run: function () {} }))
    }

    /* ---------- staying up to date ----------
       CachyPlay's watcher sends "live" only when something changed: Steam opened or closed, a game
       started, ended or crashed, or a waiting change ran. */
    function onLive(l) {
        const prev = live
        live = l
        for (const x of l.ran || []) toast(x, x.startsWith("Done") ? "success" : "error")
        if ((l.ran || []).length) toast("Steam is closed and your changes are in.", "success", { label: "Open Steam", run: openSteam })
        if (!prev) { touch(); return }
        const changed = prev.steam !== l.steam || prev.token !== l.token || (l.ran || []).length > 0
            || JSON.stringify(prev.waiting) !== JSON.stringify(l.waiting)
        if (!changed) return
        // Don't redraw under someone who's typing or has a dialog open; catch up afterwards.
        if ((ui && ui.blocked()) || busy) {
            pendingRefresh = true
            touch()
            return
        }
        pendingRefresh = false
        for (const id in insights) if (id !== selected) delete insights[id]
        load()
    }

    function catchUp() {
        if (pendingRefresh && !(ui && ui.blocked()) && !busy) {
            pendingRefresh = false
            load()
        }
    }

    function start() {
        loadAppSettings()
        try { info = now("app_info") } catch (e) { info = {} }
        hour12 = !!info.hour12
        try { lastCrash = now("last_crash") } catch (e) { lastCrash = null }
        call("live_status").then(function (l) { live = l; touch() }).catch(function () {})
        load().then(function () {
            if (info.new_install && !settings.tour_seen) ui.startTourSoon()
            else if (info.updated_from) toast("CachyPlay was updated to " + info.version + ".", "success", { label: "What's new", run: () => ui.openWhatsNew() })
        })
        // The daily check for a newer CachyPlay, unless turned off in Settings › Updates.
        if (settings.daily_check !== false) checkUpdates(true)
        // Quietly check the PC; problems show as a notice.
        runPcCheck()
    }

    /* ---------- once a minute while a game is being tested ---------- */
    property int minute: 0
    property Timer ticker: Timer {
        interval: 60000
        repeat: true
        running: true
        onTriggered: {
            app.minute++
            const id = app.selected
            const ins = id && app.insights[id]
            const p = ins && ins.progress
            if (!p || p.playing_secs === null || p.playing_secs === undefined) return
            if (["testing", "seems_to_work", "not_working"].indexOf(p.stage) < 0) return
            const secs = app.livePlaying(id)
            const running = app.runsOf(ins).find(r => r.running)
            const key = id + ":" + (running ? running.start : "")
            if (p.playing_counts && secs >= p.needed_secs && !app.runNoticed[key]) {
                app.runNoticed[key] = true
                const name = app.detail && app.detail.summary ? app.detail.summary.name : "The game"
                const msg = name + " has run " + Words.duration(p.needed_secs) + " without a crash. That counts as clean run " + Math.min(p.clean_runs + 1, 3) + " of 3 once you quit."
                app.toast(msg, "success")
                app.call("desktop_notice", { title: "Clean run reached", body: msg }).catch(function () {})
            }
        }
    }
}
