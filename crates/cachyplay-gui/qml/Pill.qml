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
    implicitWidth: label.implicitWidth + Kirigami.Units.largeSpacing * 2
    implicitHeight: label.implicitHeight + Kirigami.Units.smallSpacing
    radius: height / 2
    color: Colors.soft(tint)
    border.width: 1
    border.color: Qt.rgba(tint.r, tint.g, tint.b, 0.35)
    QQC2.Label {
        id: label
        anchors.centerIn: parent
        text: Words.possessives(pill.text)
        color: pill.strong ? pill.tint : Colors.text
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        font.weight: pill.strong ? Font.DemiBold : Font.Normal
    }
}
