// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The Overview tab: for a broken game the brief with "Fix it" first, then questions, Stability and
// Performance (every game has both), then the latest starts. A working game keeps "Keep in Steam".
// What else to try, what's ruled out and the comparison with other games are on the Fixes tab.
// Nothing is said twice.
ColumnLayout {
    id: tab
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property string appId: s.app_id
    readonly property var list: ins ? ins.suggestions || [] : []
    readonly property var p: ins ? ins.progress : null
    readonly property bool hasSummary: !!ins && !!ins.summary
    readonly property bool broken: hasSummary && Facts.needsAction(ins)
    readonly property bool working: { void App.rev; return Facts.isWorking(appId) }
    readonly property var pv: (ins && ins.performance) || { available: false, mode: "off", recordings: [] }
    // While a crash is being dealt with, performance waits: one line instead of a card.
    readonly property bool slimPerf: !!p && ["testing", "seems_to_work", "not_working"].indexOf(p.stage) >= 0
                                     && !(pv.recordings || []).length && pv.mode === "off"
    spacing: Kirigami.Units.gridUnit

    Card {
        visible: !tab.hasSummary
        Para { muted: true; say: !tab.ins ? "Loading…" : (tab.ins.error || "CachyPlay couldn't read this game's history.") }
    }

    // A game that needs fixing: what happened, why, the next step and "Fix it", first. (The
    // header then keeps to the status.)
    BriefCard { visible: tab.broken; d: tab.d; ins: tab.ins }

    // Which Proton to start on, before a start has shown which works.
    ProtonPickCard {
        appId: tab.appId
        pick: tab.ins ? tab.ins.proton_pick || null : null
        current: tab.ins && tab.ins.this_setup && tab.ins.this_setup.tool ? tab.ins.this_setup.tool : ""
    }

    // "Did it help?" for each fix applied since the last start.
    Repeater {
        model: App.keep(parent, "OverviewTab.qml:35", tab.working ? [] : tab.list.filter(x => x.ask_verdict))
        Card {
            required property var modelData
            lead: true
            title: "Did \"" + modelData.title + "\" help?"
            Para { muted: true; say: "You've played " + tab.s.name + " since you applied it." }
            Flow {
                Layout.fillWidth: true
                Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                spacing: Kirigami.Units.smallSpacing
                CButton { kind: "primary"; text: "Yes, it works now"; run: () => App.setVerdict(tab.appId, modelData.id, true) }
                CButton { text: "No, still broken"; run: () => App.setVerdict(tab.appId, modelData.id, false) }
            }
        }
    }

    // Heads-up fixes CachyPlay offers before anything goes wrong.
    Repeater {
        model: App.keep(parent, "OverviewTab.qml:52", tab.list.filter(x => x.heads_up && x.status === "new"))
        Card {
            required property var modelData
            lead: true
            title: modelData.title
            Repeater { model: App.keep(parent, "OverviewTab.qml:57", modelData.why); Para { required property var modelData; muted: true; say: modelData } }
            Para { visible: !tab.s.enabled; say: "The CachyPlay switch for this game must be on for it to be used." }
            RowLayout {
                CButton { kind: "primary"; text: "Turn on Direct3D 12"; enabled: !App.busy; run: () => App.applyFix(tab.appId, modelData.id) }
                Para { muted: true; small: true; say: "You can undo it on the Fixes tab." }
            }
        }
    }

    // A short start right after a change: was it the change, or did you just close it?
    Card {
        id: askCard
        readonly property var ask: tab.p ? tab.p.ask : null
        visible: !!ask
        // The likely answers first; "Something else" adds the rest of them right here.
        property bool more: false
        readonly property string start: ask ? ask.start : ""
        onStartChanged: more = false
        readonly property var kinds: {
            const first = ask && ask.long ? ["fine", "froze", "crash", "black_screen"] : ["froze", "crash", "black_screen", "quit"]
            return !more ? first : first.concat(Words.noteChoices.map(c => c[0]).filter(k => first.indexOf(k) < 0 && !(k === "fine" && ask && !ask.long)))
        }
        lead: true
        title: !ask ? "" : ask.long ? tab.s.name + " ran " + Words.duration(ask.secs) + ". How did it end?"
             : tab.s.name + " closed after " + Words.duration(ask.secs) + ". What happened?"
        Para { muted: true; say: !askCard.ask ? "" : askCard.ask.long ? askCard.ask.when + ". A frozen picture often leaves nothing in the logs, so CachyPlay can't tell by itself. Your answer decides whether this start counts as a clean run. Older starts can be answered in History."
            : askCard.ask.when + ", right after \"" + askCard.ask.after + "\" went on. Your answer decides whether this start counts against that change. Older starts can be answered in History." }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            Repeater {
                model: askCard.kinds
                CButton { required property var modelData; text: Words.noteText(modelData); run: () => App.setRunNote(tab.appId, tab.p.ask.start, modelData) }
            }
            CButton { visible: !askCard.more; text: "Something else"; run: () => { askCard.more = true } }
        }
        // For what no button says.
        NavLink {
            visible: askCard.more
            text: "Say it in your own words"
            run: () => { App.openRuns[tab.p.ask.start] = true; App.tab = "history"; App.touch() }
        }
    }

    // It needs nothing but its Proton: say so, so nobody adds settings it doesn't need.
    Card {
        id: alone
        readonly property var b: tab.ins ? tab.ins.by_itself || null : null
        visible: !!b
        edge: b && b.crashed > 0 ? Colors.warn : Colors.good
        title: !b ? "" : b.crashed > 0 ? "It ran well on " + b.proton + " by itself" : "Works on " + b.proton + " by itself"
        Para { say: alone.b ? Words.plural(alone.b.starts, "clean start") + ", " + Words.duration(alone.b.minutes * 60) + " in all, with nothing in the launch options and no fixes." + (alone.b.crashed > 0 ? "" : " It needs nothing else.") : "" }
        Para {
            visible: !!alone.b && alone.b.crashed > 0
            say: alone.b ? "It has crashed " + Words.times(alone.b.crashed) + " since then, with: " + alone.b.crashed_with.join(", ") + ". Try it without that first." : ""
        }
        Para {
            visible: !!alone.b && alone.b.crashed === 0 && alone.b.extra.length > 0
            say: alone.b ? "You have this in Steam's launch options, though it ran well without: " + alone.b.extra.join(" ") + ". You can take it out, unless you want it for something else." : ""
        }
        CButton { visible: !!alone.b && alone.b.crashed === 0; text: "Copy to share"; tip: "One line for a friend or ProtonDB"; run: () => App.ui.copyText(tab.s.name + " works for me on " + alone.b.proton + " with empty launch options (" + Words.duration(alone.b.minutes * 60) + " played without a crash).", "Copied.") }
    }

    // Several things changed since the last start: whatever happens next, nobody can say which did it.
    Card {
        readonly property var what: tab.ins ? tab.ins.changed_at_once || [] : []
        visible: what.length > 1
        edge: Colors.warn
        title: what.length + " things changed since the last start"
        Repeater { model: App.keep(parent, "OverviewTab.qml:changed", tab.ins ? tab.ins.changed_at_once || [] : []); Para { required property var modelData; say: "• " + modelData } }
        Para { muted: true; say: "If it runs better or worse now, it won't be clear which one did it. That's fine if you only want it to work. To find the cause, change one thing at a time from here." }
    }

    // "CachyPlay changed 2 things for this game. See or undo."
    RowLayout {
        id: changedLine
        readonly property var items: tab.ins ? (tab.ins.applied || []).filter(it => !it.temporary) : []
        visible: items.length > 0
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Icon { source: "checkmark"; implicitWidth: Kirigami.Units.iconSizes.small; implicitHeight: implicitWidth; color: Colors.good }
        QQC2.Label { text: "CachyPlay changed " + (changedLine.items.length === 1 ? "1 thing" : changedLine.items.length + " things") + " for this game." }
        NavLink { text: "See or undo"; run: () => { App.tab = "fixes"; App.touch() } }
    }

    GridLayout {
        visible: tab.hasSummary
        Layout.fillWidth: true
        columns: !tab.slimPerf && (parent ? parent.width : width) > Kirigami.Units.gridUnit * 40 ? 2 : 1
        columnSpacing: Kirigami.Units.gridUnit
        rowSpacing: Kirigami.Units.gridUnit
        StabilityCard { d: tab.d; ins: tab.ins; Layout.fillHeight: true; Layout.alignment: Qt.AlignTop }
        PerformanceCard { visible: !tab.slimPerf; d: tab.d; ins: tab.ins; Layout.fillHeight: true; Layout.alignment: Qt.AlignTop }
    }

    // "Stutters? Record the next start" while a crash is being dealt with.
    RowLayout {
        visible: tab.hasSummary && tab.slimPerf
        spacing: Kirigami.Units.smallSpacing
        Kirigami.Icon { source: "office-chart-line"; implicitWidth: Kirigami.Units.iconSizes.small; implicitHeight: implicitWidth }
        QQC2.Label { text: "Stutters?" }
        NavLink { visible: tab.pv.available; text: "Record the next start"; run: () => App.setRecording(tab.appId, "next") }
        QQC2.Label { visible: !tab.pv.available; color: Colors.muted; text: "Install MangoHud to record a start:" }
        CodeText { visible: !tab.pv.available; text: "sudo pacman -S mangohud"; Layout.fillWidth: false; implicitWidth: Kirigami.Units.gridUnit * 13 }
    }

    // "Keep in Steam" for a game that works with a fix CachyPlay adds.
    Card {
        id: keepCard
        readonly property var home: tab.p && tab.p.stage === "works_with_fix" ? Facts.fixHome(tab.d, tab.ins) : null
        visible: !!home
        lead: true
        GridLayout {
            Layout.fillWidth: true
            columns: (parent ? parent.width : width) > Kirigami.Units.gridUnit * 30 ? 2 : 1
            columnSpacing: Kirigami.Units.gridUnit
            FixHomeBlock { d: tab.d; home: keepCard.home || ({}); Layout.alignment: Qt.AlignTop }
            KeepBlock { d: tab.d; home: keepCard.home || ({}); Layout.alignment: Qt.AlignTop }
        }
    }

    // The latest starts.
    Card {
        id: recent
        visible: tab.hasSummary
        readonly property var items: tab.ins ? (tab.ins.timeline || []).slice(0, 4) : []
        RowLayout {
            Layout.fillWidth: true
            Kirigami.Heading { text: "Recent starts"; level: 3; Layout.fillWidth: true; wrapMode: Text.Wrap }
            NavLink { text: "All starts in History"; run: () => { App.tab = "history"; App.touch() } }
        }
        Repeater {
            model: App.keep(parent, "OverviewTab.qml:154", recent.items)
            RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                WhenLabel { text: Words.when(modelData.kind === "run" ? modelData.start : modelData.at) }
                // The same share of the width in every row, so the columns line up.
                Para { Layout.preferredWidth: Kirigami.Units.gridUnit * 20; say: modelData.text }
                Para {
                    // Shares the row with the words beside it (a fixed width held the card wider
                    // than the page with large text); both wrap as needed.
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 12
                    muted: true
                    say: modelData.kind === "run" ? Words.recentDetail(modelData) : modelData.what === "fix" ? "Applied by CachyPlay" : ""
                }
            }
        }
        Para { visible: recent.items.length === 0; muted: true; say: "No starts yet." }
    }

}
