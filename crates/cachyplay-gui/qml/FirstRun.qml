// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The first screen: three steps, then the games (those that crashed first). Picking one turns
// CachyPlay on for it and opens it.
ColumnLayout {
    id: first
    spacing: Kirigami.Units.gridUnit
    readonly property var list: {
        void App.rev
        return Facts.games().filter(Facts.matches).slice()
            .sort((a, b) => (b.gpu_crashes || 0) - (a.gpu_crashes || 0) || a.name.localeCompare(b.name))
    }
    Repeater {
        model: [["Pick the game.", "Type in the search box at the top to find it."],
                ["CachyPlay turns itself on for it.", "If Steam is open, that waits until Steam closes; CachyPlay can close it for you."],
                ["Start the game as usual, from Steam, Heroic or Lutris.", "CachyPlay watches the start and, if it crashes, works out why and suggests a fix."]]
        RowLayout {
            required property var modelData
            required property int index
            spacing: Kirigami.Units.largeSpacing
            Layout.fillWidth: true
            Rectangle {
                implicitWidth: Kirigami.Units.gridUnit * 1.6
                implicitHeight: implicitWidth
                radius: width / 2
                color: Colors.accentSoft
                QQC2.Label { anchors.centerIn: parent; text: String(index + 1); color: Colors.accent; font.weight: Font.Bold }
            }
            Para { say: modelData[0] + " " + modelData[1] }
        }
    }
    Flow {
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.largeSpacing
        Repeater {
            model: App.keep(parent, "FirstRun.qml:41", first.list.slice(0, 12))
            Tile {
                required property var modelData
                game: modelData
                statusText: modelData.gpu_crashes ? "Crashed " + Words.times(modelData.gpu_crashes) : ""
                onClicked: App.setEnabled(modelData.app_id, true).then(() => App.openGame(modelData.app_id))
            }
        }
    }
    Para { visible: first.list.length === 0; muted: true; say: "No games match your search." }
    Para { visible: first.list.length > 12; muted: true; say: "And " + (first.list.length - 12) + " more: search to find yours." }
    NavLink { text: "Nothing's wrong: show all my games"; run: () => { App.skipFirstRun = true; App.touch() } }
}
