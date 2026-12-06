// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A link that does something in the window ("See fixes", "Undo all").
QQC2.AbstractButton {
    id: link
    property var run: null
    onClicked: if (run) run()
    focusPolicy: Qt.StrongFocus
    Accessible.role: Accessible.Link
    Accessible.name: text
    implicitWidth: label.implicitWidth
    implicitHeight: label.implicitHeight
    contentItem: QQC2.Label {
        id: label
        text: Words.possessives(link.text)
        color: Colors.accent
        font.underline: link.hovered || link.visualFocus
        wrapMode: Text.Wrap
    }
    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
