// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A row of big numbers with small labels: "9 clean runs · 4.2 h played since".
RowLayout {
    property var pairs: []
    spacing: Kirigami.Units.gridUnit * 1.5
    Repeater {
        model: App.keep(parent, "BigNumbers.qml:13", parent.pairs.filter(Boolean))
        ColumnLayout {
            required property var modelData
            spacing: 0
            QQC2.Label { text: modelData[0]; font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.6; font.weight: Font.DemiBold }
            QQC2.Label { text: modelData[1]; color: Colors.muted; font.pointSize: Kirigami.Theme.smallFont.pointSize }
        }
    }
}
