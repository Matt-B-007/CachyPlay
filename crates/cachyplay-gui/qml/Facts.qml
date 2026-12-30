// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import CachyPlay

// What the window asks about a game: its group in the list, its status words, whether it works,
// what's being tested. Reads App's state; changes nothing.
QtObject {
    /* ---------- facts about games ---------- */
    function games() { return (App.overview && App.overview.games) || [] }
    function gameById(appId) { return games().find(g => g.app_id === appId) || null }
    function matches(g) { return !App.query || g.name.toLowerCase().indexOf(App.query) >= 0 }

    function editBlocked() {
        const o = App.overview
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

    function insightsFor(appId) { return App.insights[appId] }
    function suggestionsFor(appId) { const i = App.insights[appId]; return i ? i.suggestions : undefined }
    function progressOf(appId) { const i = App.insights[appId]; return i ? i.progress : null }
    function testingStage(p) { return !!p && (p.stage === "testing" || p.stage === "seems_to_work") }

    /* Seconds into the current start, counted on from when the insights were read, or -1. */
    function livePlaying(appId) {
        void App.minute
        const p = progressOf(appId)
        if (!p || p.playing_secs === null || p.playing_secs === undefined) return -1
        const read = App.insightsAt[appId] || Date.now()
        return p.playing_secs + Math.floor((Date.now() - read) / 1000)
    }

    function isWorking(appId) {
        const p = progressOf(appId)
        return !!p && (p.stage === "works_with_fix" || p.stage === "runs_fine")
    }

    function canQueueNow() {
        const st = App.overview && App.overview.steam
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
        if (testingStage(p)) return "Testing a fix" // how far it is: the game list and the card on Overview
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

    /* "Set to: Proton 10.0-4 · Last start: proton-cachyos-slr (11.0-20261015) · Direct3D 12". */
    function setupLine(ins) {
        return [ins.proton_line, ins.this_graphics].filter(Boolean).join(" · ")
    }

    /* Something is wrong or being tested. */
    function needsFixing(appId) {
        const ins = App.insights[appId]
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

    /* The next step in a sentence: what to do now, or that there's nothing to do. */
    function nextText(d, ins, playing) {
        const sum = ins ? ins.summary : null
        const p = ins ? ins.progress : null
        const testing = testingStage(p)
        if (!d || !sum) return ""
        const sm = d.summary
        if (playing >= 0) {
            const mins = Math.max(0, Math.round(playing / 60))
            if (testing && !p.playing_counts) return "Playing now, " + mins + " min in. " + Words.notCountingText(sm) + "."
            if (testing) {
                return playing >= p.needed_secs
                    ? "Playing now, " + mins + " min in. This run is clean: it counts once you quit."
                    : "Playing now, " + mins + " min in. Keep playing: " + Math.ceil((p.needed_secs - playing) / 60) + " more min and this run counts."
            }
            return "Playing now, " + mins + " min in."
        }
        if (testing) {
            const left = Math.max(1, 3 - p.clean_runs)
            const dur = Words.duration(p.needed_secs)
            return "Play " + dur + " without a crash" + (left === 1 ? " once more" : ", " + left + " more times (about " + Words.duration(left * Math.round(p.needed_secs / 60) * 60) + " of play)") + ", and the fix is confirmed."
        }
        if (p && p.stage === "works_with_fix") return "Nothing to do: it works with the fix in place."
        if (!sm.enabled && ["grey", "green"].indexOf(sum.light) >= 0)
            return "Nothing to do."
        if (["grey", "green"].indexOf(sum.light) >= 0) return "Nothing to do. CachyPlay checks every start."
        return sum.todo || sum.what
    }
}
