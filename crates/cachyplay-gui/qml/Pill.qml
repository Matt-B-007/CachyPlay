// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A small rounded label: a store, a status, a count.
Rectangle {
    id: pill
    property string text: ""
    property color tint: Colors.muted
    property bool strong: false
    // The other words this label can have in its column: it's as wide as the longest of them, so
    // the text beside it lines up from row to row.
    property var among: []
    FontMetrics { id: letters; font: label.font }
    implicitWidth: Math.ceil(among.reduce((w, t) => Math.max(w, letters.advanceWidth(t)), label.implicitWidth)) + Kirigami.Units.largeSpacing * 2
    implicitHeight: label.implicitHeight + Kirigami.Units.smallSpacing
    radius: height / 2
    color: Colors.soft(tint)
    border.width: 1
    border.color: Qt.rgba(tint.r, tint.g, tint.b, 0.35)
    // Never wider than the row it's in: the words shorten with "…" instead of spilling out.
    width: parent ? Math.min(implicitWidth, parent.width) : implicitWidth
    QQC2.ToolTip.text: Words.possessives(pill.text)
    QQC2.ToolTip.visible: label.truncated && pillHover.hovered
    HoverHandler { id: pillHover }
    QQC2.Label {
        id: label
        anchors.centerIn: parent
        width: Math.min(implicitWidth, pill.width - Kirigami.Units.largeSpacing * 2)
        elide: Text.ElideRight
        text: Words.possessives(pill.text)
        color: pill.strong ? pill.tint : Colors.text
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.weight: pill.strong ? Font.DemiBold : Font.Normal
    }
}
