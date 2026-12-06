// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The controller's buttons, along the bottom while a controller is in use.
QQC2.Popup {
    parent: QQC2.Overlay.overlay
    x: Kirigami.Units.gridUnit
    y: parent ? parent.height - height - Kirigami.Units.gridUnit : 0
    modal: false
    focus: false
    closePolicy: QQC2.Popup.NoAutoClose
    padding: Kirigami.Units.smallSpacing
    contentItem: RowLayout {
        spacing: Kirigami.Units.gridUnit
        Repeater {
            model: [["A", "Choose"], ["B", "Back"], ["X", "Library"], ["Y", "Report a problem"], ["LB RB", "Previous / next game"]]
            RowLayout {
                required property var modelData
                Pill { text: modelData[0]; strong: true; tint: Colors.accent }
                QQC2.Label { text: modelData[1]; color: Colors.muted }
            }
        }
    }
}
