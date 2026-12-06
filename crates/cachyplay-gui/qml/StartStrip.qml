// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The last ten starts as a strip of cells, oldest first, with a key.
ColumnLayout {
    id: strip
    property var runs: []
    property string label: ""
    readonly property var cls: ({ crash: "bad", problem: "bad", fine: "good", ok: "good", short: "skip", didnt_start: "bad", running: "live" })
    readonly property var last: runs.slice(0, 10).reverse()
    function count(c) { return last.filter(r => (cls[r.outcome] || "skip") === c).length }
    function tint(c) { return c === "bad" ? Colors.bad : c === "good" ? Colors.good : c === "live" ? Colors.accent : Colors.hover }
    visible: last.length > 0
    spacing: Kirigami.Units.smallSpacing
    Layout.fillWidth: true
    Para { say: strip.label; muted: true; small: true }
    Row {
        spacing: 3
        Layout.preferredHeight: implicitHeight
        Accessible.name: strip.last.map(r => r.text).join(", ")
        Repeater {
            model: App.keep(parent, "StartStrip.qml:25", strip.last)
            Rectangle {
                required property var modelData
                width: Kirigami.Units.gridUnit * 1.1
                height: Kirigami.Units.gridUnit * 1.1
                radius: 3
                color: strip.tint(strip.cls[modelData.outcome] || "skip")
                QQC2.ToolTip.text: Words.when(modelData.start) + ": " + modelData.text
                QQC2.ToolTip.visible: tipHover.hovered
                HoverHandler { id: tipHover }
            }
        }
    }
    // The key wraps onto more lines in a narrow card; its height follows, so it never runs into
    // what's below it.
    Flow {
        Layout.fillWidth: true
        Layout.preferredHeight: childrenRect.height
        spacing: Kirigami.Units.largeSpacing
        Repeater {
            model: [["bad", strip.count("bad") + " crashed"], ["good", strip.count("good") + " fine"], ["skip", strip.count("skip") + " didn't count"], ["live", "Playing now"]]
            RowLayout {
                required property var modelData
                visible: strip.count(modelData[0]) > 0
                spacing: Kirigami.Units.smallSpacing
                Rectangle { implicitWidth: 10; implicitHeight: 10; radius: 2; color: strip.tint(modelData[0]) }
                QQC2.Label { text: modelData[1]; color: Colors.muted; font.pointSize: Kirigami.Theme.smallFont.pointSize }
            }
        }
    }
}
