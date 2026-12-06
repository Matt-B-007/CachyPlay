// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A short answer that opens in place on click or tap (not on hover, which touch screens and
// controllers don't have).
ColumnLayout {
    id: why
    property string summary: ""
    property string body: ""
    property bool open: false
    spacing: Kirigami.Units.smallSpacing
    Layout.fillWidth: true
    QQC2.AbstractButton {
        id: head
        focusPolicy: Qt.StrongFocus
        onClicked: why.open = !why.open
        Accessible.name: why.summary
        Accessible.role: Accessible.Button
        implicitWidth: row.implicitWidth
        implicitHeight: row.implicitHeight
        contentItem: RowLayout {
            id: row
            spacing: Kirigami.Units.smallSpacing
            Kirigami.Icon {
                source: why.open ? "arrow-down" : "arrow-right"
                implicitWidth: Kirigami.Units.iconSizes.small
                implicitHeight: implicitWidth
            }
            QQC2.Label {
                text: Words.possessives(why.summary)
                color: Colors.accent
                font.underline: head.hovered || head.visualFocus
            }
        }
        HoverHandler { cursorShape: Qt.PointingHandCursor }
    }
    Para { visible: why.open; say: why.body; muted: true }
}
