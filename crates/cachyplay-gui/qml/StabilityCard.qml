// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Stability: how the game has been running, in whatever state it's in.
Card {
    id: card
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property var p: ins ? ins.progress : null
    readonly property var runs: Facts.runsOf(ins)
    readonly property var bad: runs.filter(r => r.outcome === "crash" || r.outcome === "problem")
    readonly property int playing: { void App.rev; return Facts.livePlaying(s.app_id) }
    readonly property string stage: p ? p.stage : ""
    readonly property string mode: stage === "testing" || stage === "seems_to_work" ? "testing"
        : stage === "works_with_fix" || (ins && ins.summary && ins.summary.light === "green" && bad.length) ? "works"
        : bad.length ? "broken" : "calm"
    readonly property int done: p ? Math.min(p.clean_runs, 3) : 0
    readonly property bool live: playing >= 0
    readonly property bool reached: live && !!p && playing >= p.needed_secs
    function played(list) { return list.reduce((n, r) => n + (r.secs || 0), 0) }
    edge: mode === "broken" ? Colors.bad : mode === "testing" ? Colors.warn : Colors.cardEdge
    title: "Stability"
    Accessible.name: "Stability"

    Para {
        strong: true
        color: card.reached && card.p && card.p.playing_counts ? Colors.good : Colors.text
        say: card.mode === "testing"
            ? (card.live && !card.p.playing_counts ? Words.notCountingText(card.s)
               : card.live ? (card.reached ? "This run is clean." : "This run: " + Words.duration(Math.min(card.playing, card.p.needed_secs)) + " of " + Words.duration(card.p.needed_secs) + ".")
               : card.done + " of 3 clean runs")
            : card.mode === "works" ? (card.bad.length ? "No crashes since " + Words.shortDay(card.bad[0].start) + "." : "No crashes seen.")
            : card.mode === "broken" ? (card.bad.length === 1 ? "Crashed once" : "Crashed " + card.bad.length + " times") + " in " + Words.plural(card.runs.length, "start") + "."
            : card.runs.length || (card.p && card.p.played) ? "No crashes seen." : "Not played yet."
    }

    // Three segments for three clean runs, the one being played filling up.
    ColumnLayout {
        visible: card.mode === "testing"
        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing
            Accessible.name: card.done + " of 3 clean runs done"
            Repeater {
                model: 3
                Rectangle {
                    required property int index
                    Layout.fillWidth: true
                    implicitHeight: Kirigami.Units.smallSpacing * 2
                    radius: height / 2
                    color: index < card.done ? Colors.good : Colors.hover
                    Rectangle {
                        visible: index === card.done && card.live && !!card.p && card.p.playing_counts
                        height: parent.height
                        radius: parent.radius
                        width: card.p ? parent.width * Math.min(1, card.playing / card.p.needed_secs) : 0
                        color: card.reached ? Colors.good : Colors.accent
                    }
                }
            }
        }
        // The same three equal columns as the bar, so each label sits under its own part.
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing
            Repeater {
                model: 3
                QQC2.Label {
                    required property int index
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    elide: Text.ElideRight
                    text: index < card.done ? "Done" : index === card.done ? (card.live ? "This run" : "Next run") : "To go"
                    color: Colors.muted
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                }
            }
        }
    }

    BigNumbers {
        visible: card.mode === "works"
        pairs: {
            if (card.mode !== "works") return []
            const lastBad = card.bad[0]
            const since = lastBad ? card.runs.filter(r => r.start > lastBad.start) : card.runs
            return [card.p && card.p.clean_runs ? [String(card.p.clean_runs), card.p.clean_runs === 1 ? "clean run" : "clean runs"] : null,
                    [Words.duration(card.played(since)), "played since"]]
        }
    }
    BigNumbers {
        visible: card.mode === "calm" && card.runs.length > 0
        pairs: [[String(card.runs.length), card.runs.length === 1 ? "start" : "starts"], [Words.duration(card.played(card.runs)), "played"]]
    }

    StartStrip { runs: card.runs; label: card.mode === "calm" ? "Every start so far, oldest first" : "Last 10 starts, oldest first" }

    // Fixes in place, for a game that works with them.
    ColumnLayout {
        readonly property var items: card.ins ? (card.ins.applied || []).filter(it => !it.temporary) : []
        visible: card.mode === "works" && items.length > 0
        spacing: Kirigami.Units.smallSpacing
        Para { say: "Fixes in place"; muted: true; small: true }
        Repeater {
            model: App.keep(parent, "StabilityCard.qml:108", parent.items)
            RowLayout {
                required property var modelData
                Kirigami.Icon { source: "checkmark"; implicitWidth: Kirigami.Units.iconSizes.small; implicitHeight: implicitWidth; color: Colors.good }
                Para { say: modelData.label.replace(/^Your settings: /, "") }
            }
        }
    }

    Para { visible: card.mode === "calm" && !!card.p && !!card.p.detail; muted: true; small: true; say: card.p && card.p.detail ? card.p.detail : "" }
    Para {
        visible: card.mode === "calm"
        muted: true
        small: true
        say: card.s.enabled ? "No fixes needed. CachyPlay keeps watching, and if this game ever crashes it works out why and suggests a fix."
                            : "CachyPlay is off for this game. Turn it on and it watches every start for crashes."
    }
    Item { Layout.fillHeight: true }
    NavLink {
        text: card.mode === "testing" ? "See the fix being tested" : card.mode === "calm" ? "See starts in History" : "See fixes"
        run: () => { App.tab = card.mode === "calm" ? "history" : "fixes"; App.touch() }
    }
}
