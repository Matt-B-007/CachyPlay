// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// One entry in the game list: cover, name (with Heroic or Lutris), status. Up and down move
// through the list and open the game there.
QQC2.ItemDelegate {
    id: item
    property var game: null
    property bool home: false
    readonly property bool current: home ? !App.selected : !!game && App.selected === game.app_id
    property string appId: game ? game.app_id : ""
    readonly property bool isRailItem: true
    signal stepped(int dir)
    Layout.fillWidth: true
    // The open game: a light orange tint and an orange bar on the left. The text keeps its own
    // colours, so it stays easy to read (a full-colour selection made it hard to see).
    background: Rectangle {
        color: item.current ? Colors.selected : item.hovered ? Colors.hover : "transparent"
        Rectangle {
            visible: item.current
            width: Kirigami.Units.smallSpacing
            height: parent.height
            color: Colors.accent
        }
        Rectangle {
            anchors.fill: parent
            visible: item.visualFocus
            color: "transparent"
            border.width: 2
            border.color: Colors.accent
            radius: Kirigami.Units.cornerRadius
        }
    }
    Accessible.name: home ? "Library" : game.name + ", " + Words.statusText(game)
    onClicked: home ? (App.ui.closeSettings(), App.goHome()) : App.openGame(game.app_id)
    Keys.onDownPressed: stepped(1)
    Keys.onUpPressed: stepped(-1)
    contentItem: RowLayout {
        spacing: Kirigami.Units.largeSpacing
        Item {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 2
            Layout.preferredHeight: Kirigami.Units.gridUnit * 2.6
            CoverArt {
                anchors.fill: parent
                visible: !item.home
                appId: item.appId
                name: item.game ? item.game.name : ""
            }
            Rectangle {
                anchors.fill: parent
                visible: item.home
                radius: Kirigami.Units.cornerRadius
                color: Colors.accentSoft
                Kirigami.Icon {
                    anchors.centerIn: parent
                    source: "input-gamepad"
                    implicitWidth: Kirigami.Units.iconSizes.smallMedium
                    implicitHeight: implicitWidth
                    color: Colors.accent
                }
            }
        }
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            RowLayout {
                spacing: Kirigami.Units.smallSpacing
                Layout.fillWidth: true
                QQC2.Label {
                    text: item.home ? "Library" : Words.possessives(item.game.name)
                    elide: Text.ElideRight
                    font.weight: item.current ? Font.DemiBold : Font.Normal
                    color: Colors.text
                    Layout.fillWidth: true
                }
                Pill {
                    visible: !item.home && Words.storeTag(item.appId) !== ""
                    text: Words.storeTag(item.appId)
                    QQC2.ToolTip.text: "From " + text
                }
            }
            StatusLine {
                Layout.fillWidth: true
                light: item.home ? "grey" : item.game.light
                text: item.home ? "All games at a glance" : Words.statusText(item.game)
                visible: true
            }
        }
    }
}
