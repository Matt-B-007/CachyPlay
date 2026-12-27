// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Recent starts as bars (height = minutes played), with fixes, Proton switches, driver and game
// updates marked between them. Click a bar for that start in the list below.
Card {
    id: card
    property var d: null
    property var ins: null
    signal openRun(string start)
    readonly property var items: ins ? (ins.timeline || []).slice().reverse() : []
    readonly property var runs: items.filter(it => it.kind === "run").slice(-14)
    readonly property real maxSecs: Math.max.apply(null, [60].concat(runs.map(r => r.secs || 0)))
    readonly property var marks: {
        if (!runs.length) return []
        const first = Words.parse(runs[0].start)
        return items.filter(it => it.kind === "event" && Words.parse(it.at) >= first && it.what !== "off").map(m => {
            const t = Words.parse(m.at)
            let i = runs.findIndex(r => Words.parse(r.start) > t)
            if (i < 0) i = runs.length
            return { slot: i, m: m }
        })
    }
    readonly property int slot: Kirigami.Units.gridUnit * 2.5
    readonly property int barTop: Kirigami.Units.gridUnit
    readonly property int barArea: Kirigami.Units.gridUnit * 5
    readonly property var barTint: ({ fine: Colors.good, crash: Colors.bad, problem: Colors.bad, short: Colors.warn, didnt_start: Colors.warn, running: Colors.accent, ok: Colors.muted })

    RowLayout {
        Layout.fillWidth: true
        Kirigami.Heading { text: "Starts at a glance"; level: 3; Layout.fillWidth: true; wrapMode: Text.Wrap }
        QQC2.Label { visible: card.runs.length > 0; text: "Bar height = minutes played"; color: Colors.muted; font.pointSize: Kirigami.Theme.smallFont.pointSize }
    }
    Para {
        visible: card.runs.length === 0
        muted: true
        say: !card.ins ? "Loading…" : card.d.summary.enabled ? "Start the game from " + Words.launcherName(card.d.app_id) + " and it shows up here."
                                                              : "Starts show up here once you play the game from " + Words.launcherName(card.d.app_id) + "."
    }
    Item {
        visible: card.runs.length > 0
        // Room for the bars, and for the last day's label under them (in a wide font it's wider
        // than a bar's slot).
        Layout.preferredWidth: Math.ceil(Math.max(card.runs.length * card.slot + card.slot / 2,
                                                   (card.runs.length - 1) * card.slot + 6 + dayText.widest + Kirigami.Units.smallSpacing))
        // Measured in the day labels' own font (a label just like them, never shown).
        QQC2.Label { id: dayTwin; visible: false; font.pointSize: Kirigami.Theme.smallFont.pointSize }
        FontMetrics {
            id: dayText
            font: dayTwin.font
            readonly property real widest: Math.max(advanceWidth("May 30"), advanceWidth("Sep 30"), advanceWidth("Dec 31"), advanceWidth("Wed 30"))
        }
        Layout.preferredHeight: card.barTop + card.barArea + Kirigami.Units.gridUnit * 1.4
        Accessible.name: "Recent starts, oldest first"
        Repeater {
            model: App.keep(parent, "StartsChart.qml:50", card.marks)
            Item {
                required property var modelData
                x: modelData.slot * card.slot + 2
                y: 0
                width: 10
                height: card.barTop + card.barArea
                Rectangle { x: 0; width: 2; height: parent.height; color: modelData.m.what === "driver" ? Colors.warn : Colors.accent; opacity: 0.8 }
                QQC2.ToolTip.text: Words.when(modelData.m.at) + ": " + modelData.m.text
                QQC2.ToolTip.visible: markHover.hovered
                HoverHandler { id: markHover }
            }
        }
        Repeater {
            model: App.keep(parent, "StartsChart.qml:64", card.runs)
            QQC2.AbstractButton {
                id: bar
                required property var modelData
                required property int index
                readonly property real secs: modelData.secs === null || modelData.secs === undefined ? (modelData.running ? card.maxSecs / 3 : 0) : modelData.secs
                readonly property bool off: !modelData.through_cachyplay
                readonly property string label: Words.when(modelData.start) + ": " + modelData.text + (off ? (modelData.fix_in_steam ? " (CachyPlay off, fix in Steam)" : " (CachyPlay off)") : "")
                x: index * card.slot + 8
                y: card.barTop
                width: card.slot - 8
                height: card.barArea
                focusPolicy: Qt.StrongFocus
                Accessible.name: label
                onClicked: card.openRun(modelData.start)
                QQC2.ToolTip.text: label
                QQC2.ToolTip.visible: hovered || visualFocus
                background: Item {
                    Rectangle {
                        anchors.bottom: parent.bottom
                        width: parent.width - 4
                        height: Math.max(6, Math.round(bar.secs / card.maxSecs * card.barArea))
                        radius: 3
                        color: card.barTint[bar.modelData.outcome] || Colors.muted
                        opacity: bar.off ? 0.45 : 1
                        border.width: bar.visualFocus ? 2 : 0
                        border.color: Colors.text
                    }
                }
            }
        }
        Repeater {
            model: App.keep(parent, "StartsChart.qml:96", card.runs)
            QQC2.Label {
                required property var modelData
                required property int index
                // Each day is labelled under its first start.
                visible: index === 0 || Words.monthDay(card.runs[index - 1].start) !== Words.monthDay(modelData.start)
                x: index * card.slot + 6
                y: card.barTop + card.barArea + 4
                // Never past the chart's edge, whatever the font: it shortens with "…" instead.
                width: Math.min(implicitWidth, parent.width - x)
                elide: Text.ElideRight
                text: Words.monthDay(modelData.start)
                color: Colors.muted
                font.pointSize: Kirigami.Theme.smallFont.pointSize
            }
        }
    }
    // The key and the hint as one wrapping line, coloured squares in the text: it wraps like any
    // paragraph (a flowing row of separate pieces could end up past the card's edge).
    QQC2.Label {
        visible: card.runs.length > 0
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        textFormat: Text.StyledText
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        color: Colors.text
        text: [[Colors.good, "Ran fine", true, 1], [Colors.bad, "Crashed", true, 1],
               [Colors.muted, "Cause unknown", card.runs.some(r => r.outcome === "unsure"), 1],
               [Colors.warn, "Closed early", card.runs.some(r => r.outcome === "short" || r.outcome === "didnt_start"), 1],
               [Colors.good, "CachyPlay off", card.runs.some(r => !r.through_cachyplay), 0.45],
               [Colors.accent, "Fix or game update", card.marks.some(m => m.m.what !== "driver"), 1],
               [Colors.warn, "Driver update", card.marks.some(m => m.m.what === "driver"), 1]]
            .filter(k => k[2])
            .map(k => "<font color=\"" + Qt.tint(Colors.card, Qt.rgba(k[0].r, k[0].g, k[0].b, k[3])) + "\">■</font>&nbsp;" + k[1])
            .join("&nbsp;&nbsp;&nbsp; ")
            + "&nbsp;&nbsp;&nbsp; <font color=\"" + Qt.tint(Colors.card, Colors.muted) + "\">Click a bar for that start's details.</font>"
    }
}
