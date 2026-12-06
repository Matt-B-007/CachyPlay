// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Keyboard shortcuts.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    modal: true
    padding: Kirigami.Units.gridUnit
    readonly property var keys: [["Ctrl+K", "Search games, fixes, settings and actions"], ["Ctrl+,", "Settings"], ["?", "This list of shortcuts"],
        ["F1", "Help menu"], ["/", "Search games"], ["↑ ↓", "Move through the game list"],
        ["Esc", "Close a dialog, or go back from Settings"], ["Ctrl+Q", "Quit CachyPlay"]]
    contentItem: ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Heading { text: "Keyboard shortcuts"; level: 2 }
        GridLayout {
            columns: 2
            columnSpacing: Kirigami.Units.gridUnit
            rowSpacing: Kirigami.Units.smallSpacing
            Repeater {
                model: dlg.keys.length * 2
                QQC2.Label {
                    required property int index
                    readonly property var k: dlg.keys[Math.floor(index / 2)]
                    text: index % 2 ? k[1] : k[0]
                    font: index % 2 ? Kirigami.Theme.defaultFont : Kirigami.Theme.fixedWidthFont
                    color: index % 2 ? Colors.text : Colors.accent
                }
            }
        }
        CButton { text: "Close"; Layout.alignment: Qt.AlignRight; run: () => dlg.close() }
    }
}
