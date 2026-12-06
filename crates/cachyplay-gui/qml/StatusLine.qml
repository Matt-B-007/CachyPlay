// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A dot and the words for a game's status, as in the game list.
RowLayout {
    property string light: "grey"
    property string text: ""
    spacing: Kirigami.Units.smallSpacing
    Light { light: parent.light; Layout.alignment: Qt.AlignVCenter }
    QQC2.Label {
        text: Words.possessives(parent.text)
        color: Colors.muted
        elide: Text.ElideRight
        Layout.fillWidth: true
        font.pointSize: Kirigami.Theme.smallFont.pointSize
    }
}
