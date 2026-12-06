// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A game as a tile: its cover, name and status.
QQC2.ItemDelegate {
    id: tile
    property var game: ({})
    property string statusText: Words.statusText(game)
    width: Kirigami.Units.gridUnit * 8.5
    padding: Kirigami.Units.smallSpacing
    Accessible.name: game.name + ", " + statusText
    contentItem: ColumnLayout {
        spacing: Kirigami.Units.smallSpacing
        CoverArt {
            Layout.fillWidth: true
            Layout.preferredHeight: width * 1.5
            appId: tile.game.app_id || ""
            name: tile.game.name || ""
        }
        QQC2.Label {
            text: Words.possessives(tile.game.name)
            elide: Text.ElideRight
            font.weight: Font.DemiBold
            Layout.fillWidth: true
        }
        StatusLine { visible: tile.statusText !== ""; light: tile.game.light || "grey"; text: tile.statusText; Layout.fillWidth: true }
    }
}
