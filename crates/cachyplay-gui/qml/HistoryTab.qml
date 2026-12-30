// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The History tab: how a clean run is counted, frame-time recordings, the starts chart, every
// start and change, driver crashes, and what to tell NVIDIA or the developer.
ColumnLayout {
    id: tab
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property string appId: s.app_id
    readonly property var p: ins ? ins.progress : null
    readonly property var pv: ins ? ins.performance : null
    readonly property var items: ins ? ins.timeline || [] : []
    readonly property bool working: { void App.rev; return Facts.isWorking(appId) }
    spacing: Kirigami.Units.gridUnit

    function openRun(start) {
        App.openRuns[start] = true
        App.touch()
        for (let i = 0; i < runList.count; i++) {
            const row = runList.itemAt(i)
            if (row && row.entry && row.entry.start === start) { App.ui.scrollTo(row); break }
        }
    }

    // How a clean run is counted, and the online-only choice.
    Card {
        visible: !!tab.p && !!tab.p.fix_label
        Para { muted: true; say: tab.p ? "A clean run is " + tab.p.needed_text + (tab.p.online_only ? ", online." : ".") : "" }
        WrapCheck {
            text: "The problem only happens online (only online starts count)"
            checked: !!tab.p && !!tab.p.online_only
            onToggled: App.setOnlineOnly(tab.appId, checked)
        }
    }

    // Several things changed since the last start: whatever happens next, nobody can say which did it.
    Card {
        readonly property var what: tab.ins ? tab.ins.changed_at_once || [] : []
        visible: what.length > 1
        edge: Colors.warn
        title: what.length + " things changed since the last start"
        Repeater { model: App.keep(parent, "HistoryTab.qml:changed", tab.ins ? tab.ins.changed_at_once || [] : []); Para { required property var modelData; say: "• " + modelData } }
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

    // Record every start.
    Card {
        visible: !!tab.pv && tab.pv.available
        RowLayout {
            Layout.fillWidth: true
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 0
                Para { say: "Record every start"; strong: true }
                Para { muted: true; say: "Frame times and what slowed them down, with nothing shown on screen. Uses MangoHud." }
            }
            QQC2.Switch {
                checked: !!tab.pv && tab.pv.mode === "every"
                Accessible.name: "Record every start of " + tab.s.name
                onToggled: App.setRecording(tab.appId, checked ? "every" : "off")
            }
        }
    }

    // The first start after a fix, next to the one before.
    Card {
        id: compareRec
        readonly property var c: tab.pv ? tab.pv.compare : null
        visible: !!c
        edge: c && c.helped ? Colors.good : Colors.cardEdge
        RowLayout {
            Layout.fillWidth: true
            Kirigami.Heading {
                text: compareRec.c ? "First start with " + compareRec.c.fix.replace(/^Capped at /, "the ").replace(/ FPS$/, " FPS cap") : ""
                level: 3
                Layout.fillWidth: true
                wrapMode: Text.Wrap
            }
            Pill { visible: !!compareRec.c && compareRec.c.helped; tint: Colors.good; strong: true; text: "It helped" }
            QQC2.Label { visible: !!compareRec.c && !compareRec.c.helped; text: "No better yet"; color: Colors.muted }
        }
        BigNumbers {
            pairs: !compareRec.c ? [] : [
                [compareRec.c.before_count + " → " + compareRec.c.after_count, compareRec.c.cause ? Words.cause[compareRec.c.cause].replace("The GPU slowed down", "Heat") + " hitches" : "Hitches"],
                [Math.round(compareRec.c.before_low) + " → " + Math.round(compareRec.c.after_low) + " FPS", "Slowest 1% of frames"],
                compareRec.c.before_temp !== null && compareRec.c.before_temp !== undefined && compareRec.c.after_temp !== null && compareRec.c.after_temp !== undefined
                    ? [Math.round(compareRec.c.before_temp) + " → " + Math.round(compareRec.c.after_temp) + " °C", "Hottest GPU"] : null]
        }
    }

    Repeater {
        model: App.keep(parent, "HistoryTab.qml:88", tab.pv ? tab.pv.recordings || [] : [])
        RecordingCard {
            required property var modelData
            required property int index
            appId: tab.appId
            ins: tab.ins
            rec: modelData
            older: index > 0
        }
    }

    Card {
        visible: !!tab.pv && !!tab.pv.connection
        title: "Felt laggy, but the frames were smooth"
        Para { say: tab.pv && tab.pv.connection ? tab.pv.connection : "" }
    }

    StartsChart { d: tab.d; ins: tab.ins; onOpenRun: start => tab.openRun(start) }

    // Every start and change, newest first.
    Card {
        title: "Recent starts"
        Para {
            visible: tab.items.length === 0
            muted: true
            say: "No starts recorded yet. Start the game from " + Words.launcherName(tab.d.app_id) + " and it shows up here."
        }
        Repeater {
            id: runList
            model: App.keep(parent, "HistoryTab.qml:117", tab.items)
            RunRow {
                required property var modelData
                entry: modelData
                d: tab.d
                ins: tab.ins
                items: tab.items
            }
        }
        // Changes made outside CachyPlay (a driver option, removed DLC, a BIOS setting): noted
        // here, they show in this list and in bug reports, so later starts are read with them.
        Kirigami.Separator { Layout.fillWidth: true }
        Para { say: "Changed something yourself, outside CachyPlay?"; muted: true }
        RowLayout {
            Layout.fillWidth: true
            QQC2.TextField {
                id: mine
                Layout.fillWidth: true
                maximumLength: 200
                placeholderText: "For example: removed the high-res texture pack"
                onAccepted: addMine.run()
            }
            CButton {
                id: addMine
                icon.name: "list-add"
                text: "Add the change"
                enabled: mine.text.trim().length > 0
                run: () => { const t = mine.text; mine.text = ""; App.addMyChange(tab.d.app_id, t) }
            }
        }
    }

    Card {
        visible: !tab.items.some(it => it.kind === "run" && it.outcome === "crash") && tab.d.crashes.length > 0
        title: "Graphics driver crashes"
        Repeater {
            model: App.keep(parent, "HistoryTab.qml:132", tab.d.crashes)
            RowLayout {
                required property var modelData
                WhenLabel { text: modelData.when }
                Para { say: modelData.what }
            }
        }
    }

    // Posts for NVIDIA and the developer are for a game that's still broken.
    Card {
        visible: !!tab.ins && !!tab.ins.nvidia_report && !tab.working
        title: "Tell NVIDIA"
        Para { muted: true; say: "The same driver error keeps happening. Run sudo nvidia-bug-report.sh in a terminal, then post this on NVIDIA's Linux forum with nvidia-bug-report.log.gz and a CachyPlay bug report attached." }
        CodeText { text: tab.ins && tab.ins.nvidia_report ? tab.ins.nvidia_report : "" }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            CButton {
                kind: "primary"
                text: "Tell NVIDIA…"
                run: () => App.ui.openReport({ appId: tab.appId, destination: "nvidia", description: tab.ins.nvidia_report, summary: tab.s.name + ": driver error (Xid) keeps happening" })
            }
            CButton { text: "Copy text"; run: () => App.ui.copyText(tab.ins.nvidia_report, "Copied. Paste it into your post.") }
        }
    }
    Card {
        visible: !!tab.ins && !!tab.ins.developer_report && !tab.working
        title: "Tell the developer"
        Para { muted: true; say: "Developers fix what they can see. Copy this, post it in the game's Steam discussions (or the developer's Discord), and attach a bug report." }
        CodeText { text: tab.ins && tab.ins.developer_report ? tab.ins.developer_report : "" }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            CButton {
                kind: "primary"
                text: "Tell the developer…"
                run: () => App.ui.openReport({ appId: tab.appId, destination: "steam", description: tab.ins.developer_report, discussions: tab.ins.discussions_url, summary: tab.s.name + " problem on Linux (Proton)" })
            }
            CButton { text: "Copy text"; run: () => App.ui.copyText(tab.ins.developer_report, "Copied. Paste it into your post.") }
        }
    }
}
