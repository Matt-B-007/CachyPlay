// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Something to install once, with the command to copy into a terminal.
ColumnLayout {
    property string what: ""
    property string command: ""
    Layout.fillWidth: true
    spacing: Kirigami.Units.smallSpacing
    Para { say: parent.what }
    RowLayout {
        Layout.fillWidth: true
        CodeText { text: parent.parent.command }
        CButton { text: "Copy"; run: () => App.ui.copyText(parent.parent.command, "Copied. Paste it into a terminal.") }
    }
}
