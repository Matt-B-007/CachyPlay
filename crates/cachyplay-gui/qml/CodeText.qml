// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// Launch options, commands and settings: monospace, selectable, wrapping only between options.
Rectangle {
    id: box
    property string text: ""
    Layout.fillWidth: true
    implicitHeight: edit.implicitHeight + Kirigami.Units.smallSpacing * 2
    radius: Kirigami.Units.cornerRadius
    color: Colors.hover
    TextEdit {
        id: edit
        anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Kirigami.Units.smallSpacing * 2 }
        // Non-breaking hyphens and spaces inside an option keep "-nosplash" in one piece.
        text: box.text.replace(/-/g, "‑")
        readOnly: true
        selectByMouse: true
        wrapMode: TextEdit.Wrap
        color: Colors.text
        selectionColor: Colors.selected
        font: Kirigami.Theme.fixedWidthFont
        Accessible.name: box.text
    }
}
