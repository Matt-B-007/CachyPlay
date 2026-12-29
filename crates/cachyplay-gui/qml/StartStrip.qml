// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The last ten starts as a strip of cells, oldest first, with a key. A plain column, not a column
// layout: each part is exactly as tall as it is, so wrapped words always make the strip taller
// (a layout inside a card inside a grid didn't follow the wrapping and left it too short).
Column {
    id: strip
    property var runs: []
    property string label: ""
    readonly property var cls: ({ crash: "bad", problem: "bad", fine: "good", ok: "good", short: "early", running: "live", unsure: "skip" })
    readonly property var last: runs.slice(0, 10).reverse()
    function count(c) { return last.filter(r => (cls[r.outcome] || "skip") === c).length }
    function tint(c) { return c === "bad" ? Colors.bad : c === "good" ? Colors.good : c === "live" ? Colors.accent : c === "early" ? Colors.warn : Colors.hover }
    visible: last.length > 0
    spacing: Kirigami.Units.smallSpacing
    Layout.fillWidth: true
    Para { say: strip.label; muted: true; small: true; width: strip.width }
    Row {
        spacing: 3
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
    // The key: one line of text with a coloured square before each count. As plain text it wraps
    // like any paragraph and the card grows with it (a row of separate pieces didn't, and ran into
    // what's below).
    QQC2.Label {
        width: strip.width
        wrapMode: Text.Wrap
        textFormat: Text.StyledText
        color: Colors.muted
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        text: [["bad", strip.count("bad") + " crashed"], ["good", strip.count("good") + " fine"],
               ["early", strip.count("early") + " closed early"], ["skip", strip.count("skip") + " didn't count"], ["live", "Playing now"]]
            .filter(k => strip.count(k[0]) > 0)
            .map(k => "<font color=\"" + Qt.tint(Colors.card, strip.tint(k[0])) + "\">■</font>&nbsp;" + k[1])
            .join("&nbsp;&nbsp;&nbsp; ")
    }
}
