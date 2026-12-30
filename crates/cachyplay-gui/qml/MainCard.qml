// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The one card on Overview: what happened in a sentence, the last starts, and the next step with
// at most one orange button. Everything else about the game is a link under it.
Card {
    id: card
    objectName: "brief"
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property string appId: s.app_id
    readonly property var sum: ins ? ins.summary : null
    readonly property var p: ins ? ins.progress : null
    readonly property int playing: { void App.rev; return Facts.livePlaying(appId) }
    readonly property bool ready: !!sum
    readonly property bool broken: ready && Facts.needsAction(ins)
    readonly property bool testing: ready && Facts.testingStage(p)
    readonly property bool works: ready && !broken && !testing && !!p && (p.stage === "works_with_fix" || p.stage === "runs_fine")
    readonly property string mode: broken ? "broken" : testing ? "testing" : works ? "works" : "calm"
    readonly property var runs: Facts.runsOf(ins).filter(r => !r.running)
    // It needs nothing but its Proton: said here, so nobody adds settings it doesn't need.
    readonly property var alone: ins ? ins.by_itself || null : null
    readonly property var applied: ins ? (ins.applied || []).filter(it => !it.temporary) : []
    readonly property bool fixable: broken && !!sum.fix_id
    readonly property bool canClose: playing >= 0 && Words.launcherName(appId) === "Steam"
    readonly property bool canUndo: testing && applied.length === 1
    readonly property bool canShare: works && !!alone && alone.crashed === 0
    readonly property var changed: ins ? ins.changed_at_once || [] : []
    readonly property var home: ins && !broken ? Facts.fixHome(d, ins) : null
    lead: fixable
    edge: fixable ? Colors.accent : broken ? Colors.bad : testing ? Colors.warn : works ? Colors.good : Colors.cardEdge

    function isBad(r) { return r.outcome === "crash" || r.outcome === "problem" }
    /* How many of the newest starts went wrong, one after the other. */
    function badInARow() {
        const n = runs.findIndex(r => !isBad(r))
        return n < 0 ? runs.length : n
    }
    function headline() {
        if (broken) {
            if (p && p.broke_after) return "It stopped working after a driver update"
            const n = badInARow()
            const verb = n && runs.slice(0, n).every(r => r.outcome === "crash") ? "It crashed" : "It had a problem"
            if (n === 1) return verb + " the last time you played"
            if (n > 1) return verb + " the last " + (["", "", "two", "three", "four", "five"][n] || n) + " times you played"
            return p && p.headline && p.stage === "not_working" ? p.headline : Words.lightText[sum.light]
        }
        if (testing && !p.fix_label) return "Playing now"
        if (testing) {
            if (playing >= p.needed_secs && p.playing_counts) return "This run is clean"
            const left = Math.max(1, 3 - p.clean_runs)
            return ["", "One more clean run and it's confirmed", "Two more clean runs and it's confirmed", "Three clean runs and it's confirmed"][left]
        }
        if (alone) return alone.crashed > 0 ? "It ran well on " + alone.proton + " by itself" : "It works on " + alone.proton + " by itself"
        if (p && p.stage === "works_with_fix") return "It works with the fix"
        if (works) return runs.some(isBad) ? "It works again" : "It runs fine"
        return p && p.played ? "Not sure yet" : "Not played yet"
    }
    /* What it's based on: the fix being tested, the clean runs, or the play time. */
    function facts() {
        if (broken) return [sum.what, sum.why].filter(Boolean).join(" ")
        if (testing) return p.fix_label ? "Testing: " + Words.changesText(p.fix_label) + "." : ""
        if (alone) return Words.plural(alone.starts, "clean start") + ", " + Words.duration(alone.minutes * 60) + " in all, with nothing in the launch options and no fixes." + (alone.crashed > 0 ? "" : " It needs nothing else.")
        if (p && p.stage === "works_with_fix") return "The fix: " + Words.changesText(p.fix_label || "your change") + "." + (p.detail ? " " + p.detail : "")
        const secs = runs.reduce((n, r) => n + (r.secs || 0), 0)
        return p && p.detail ? p.detail : runs.length ? Words.plural(runs.length, "start") + ", " + Words.duration(secs) + " played" + (runs.some(isBad) ? "." : ", no crashes seen.") : ""
    }

    Para { visible: !card.ready; muted: true; say: !card.ins ? "Loading…" : (card.ins.error || "CachyPlay couldn't read this game's history.") }

    Para {
        visible: !!card.s.removed_in_steam && !card.s.waiting
        color: Colors.warn
        say: "CachyPlay was removed from this game's launch options in Steam. Editing launch options in Steam replaces the whole line, including CachyPlay's part. Turn the CachyPlay switch back on to put it back; your new options are kept. Tip: use \"Try these settings\" on the Setup tab (under Advanced) instead, so Steam's launch options never change."
    }

    Kirigami.Heading {
        objectName: "headline"
        visible: card.ready
        text: card.ready ? card.headline() : ""
        level: 2
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }
    Para { visible: card.ready && say !== ""; say: card.ready ? card.facts() : "" }
    // It ran well without what it has now.
    Para {
        visible: card.ready && !!card.alone && card.alone.crashed > 0
        say: card.alone ? (card.broken || card.testing ? "It ran well on " + card.alone.proton + " with nothing added. " : "") + "It has crashed " + Words.times(card.alone.crashed) + " since then, with: " + card.alone.crashed_with.join(", ") + ". Try it without that first." : ""
    }
    Para {
        visible: card.ready && !card.broken && !!card.alone && card.alone.crashed === 0 && card.alone.extra.length > 0
        say: card.alone ? "You have this in Steam's launch options, though it ran well without: " + card.alone.extra.join(" ") + ". You can take it out, unless you want it for something else." : ""
    }

    StartBars { visible: card.ready && bars > 0; appId: card.appId; ins: card.ins; Layout.fillWidth: true }

    // The next step.
    Para {
        objectName: "nextStep"
        visible: card.ready && say !== ""
        say: !card.ready ? "" : card.broken && card.playing < 0 ? (card.fixable ? "" : card.sum.todo || "") : Facts.nextText(card.d, card.ins, card.playing)
    }
    WhyNote {
        visible: card.testing && card.playing < 0 && !!card.p.fix_label
        summary: card.p ? "Why " + Words.duration(card.p.needed_secs) + "?" : ""
        body: card.p ? (card.p.needed_why || "A clean run is " + card.p.needed_text + ".") : ""
    }
    Flow {
        id: actions
        // From the facts, not from the buttons: inside a hidden row every button counts as hidden.
        visible: card.fixable || card.canClose || card.canUndo || card.canShare
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.largeSpacing
        CButton {
            objectName: "fixIt"
            visible: card.fixable
            kind: "primary"
            text: App.busy ? "Fixing…" : "Fix it"
            enabled: !App.busy
            run: () => App.fixIt(card.appId)
        }
        // A frozen game can't be quit from inside. Steam's own games only: CachyPlay finds their
        // programs by Steam's number.
        CButton {
            objectName: "closeFrozen"
            visible: card.canClose
            text: "It's frozen: close it"
            tip: "Ends the game and writes down that it froze"
            enabled: !App.busy
            run: () => App.closeFrozen(card.appId, card.s.name)
        }
        CButton {
            objectName: "undoChange"
            visible: card.canUndo
            text: "Undo this change"
            enabled: !App.busy
            run: () => App.undoChange(card.appId, card.applied[0])
        }
        CButton {
            objectName: "copyShare"
            visible: card.canShare
            text: "Copy to share"
            tip: "One line for a friend or ProtonDB"
            run: () => App.ui.copyText(card.s.name + " works for me on " + card.alone.proton + " with empty launch options (" + Words.duration(card.alone.minutes * 60) + " played without a crash).", "Copied.")
        }
        Para {
            visible: card.fixable
            width: Math.min(implicitWidth, actions.width)
            muted: true
            say: card.fixable && card.sum.fix_label ? "Fix it tries: " + card.sum.fix_label + ". You can undo it." : ""
        }
    }

    // Everything else, one click away.
    Kirigami.Separator { visible: card.ready; Layout.fillWidth: true }
    Flow {
        objectName: "moreLinks"
        visible: card.ready
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.gridUnit
        Repeater {
            model: App.keep(card, "MainCard.links", card.ready ? card.links() : [])
            NavLink {
                required property var modelData
                objectName: "link-" + modelData[0]
                text: modelData[1]
                run: () => card.follow(modelData[0])
            }
        }
    }

    function links() {
        const out = [["check", "Check this game"]]
        if (broken || (testing && p.fix_label)) out.push(["fixes", fixable || testing ? "Other fixes" : "What to try"])
        else if (applied.length) out.push(["fixes", Words.plural(applied.length, "change") + " in place"])
        if (changed.length > 1) out.push(["changed", changed.length + " things changed since the last start"])
        if (ins.proton_pick) out.push(["fixes-proton", runs.length ? "Which Proton to try" : "Which Proton to start on"])
        if (home && p && p.stage === "works_with_fix" && !home.in_steam) out.push(["fixes-keep", "Keep the fix in Steam"])
        out.push(["setup", "Performance"])
        if (runs.length) out.push(["history", "All starts"])
        // The player may know better than the log what the newest start did.
        const last = runs[0]
        if (broken && last && !p.ask && !(last.note && last.note.kind)) out.push(["end", "Something else happened"])
        if (broken) out.push(["report", "Report a problem"])
        return out
    }
    function follow(where) {
        if (where === "check") { App.ui.openCheck(appId, s.name); return }
        if (where === "report") { App.ui.openReport({ appId: appId }); return }
        if (where === "end") {
            const r = runs[0]
            App.ui.openEnd({ app_id: appId, name: s.name, start: r.start, when: Words.when(r.start), secs: r.secs || 0, long: (r.secs || 0) >= 180, after: "" })
            return
        }
        App.tab = where === "setup" ? "settings" : where === "changed" ? "history" : where.replace(/-.*/, "")
        App.touch()
    }
}
