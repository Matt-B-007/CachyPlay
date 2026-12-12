// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// Every game as a tile, filtered by All / Working / CachyPlay on and the search box.
ColumnLayout {
    id: grid
    property var games: []
    readonly property var list: {
        void App.rev
        return games.filter(Facts.matches)
            .filter(g => App.homeFilter === "on" ? g.enabled : App.homeFilter === "working" ? Facts.railGroup(g) === 2 : true)
            .slice().sort((a, b) => Facts.railGroup(a) - Facts.railGroup(b) || a.name.localeCompare(b.name))
    }
    Flow {
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.largeSpacing
        Repeater {
            model: App.keep(parent, "TileGrid.qml:21", grid.list)
            Tile { required property var modelData; game: modelData; onClicked: App.openGame(modelData.app_id) }
        }
    }
    Para {
        visible: grid.list.length === 0
        muted: true
        say: App.query ? "No games match your search." : App.homeFilter === "on" ? "CachyPlay isn't on for any game yet. Open a game and turn on its switch." : "No games here yet."
    }
}
