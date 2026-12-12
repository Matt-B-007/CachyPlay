// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The Library: games that need you (with their next step), this PC at a glance, and every game
// as a tile. Before CachyPlay is used for any game, one question instead: which game is giving
// you trouble?
QQC2.ScrollView {
    id: home
    contentWidth: availableWidth
    // A scrolling page's natural width is "content width + padding", and its content width is its
    // own width: so it doesn't have one of its own. Set, so the window never sizes it by itself.
    implicitWidth: Kirigami.Units.gridUnit * 20
    readonly property var games: { void App.rev; return Facts.games() }
    readonly property var groups: Facts.railGroups(games)
    readonly property int onCount: games.filter(g => g.enabled).length
    readonly property bool firstRun: games.length > 0 && !games.some(g => g.enabled || g.waiting) && !App.skipFirstRun
    readonly property var notices: { void App.rev; return Notices.banners().filter(b => !b.noticeOnly) }

    ColumnLayout {
        width: home.availableWidth
        spacing: Kirigami.Units.gridUnit

        // A band of the rendered fins behind the heading.
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: Kirigami.Units.gridUnit * 7
            Image {
                anchors.fill: parent
                source: "qrc:/cachyplay/renders/hero-" + (Colors.dark ? "dark" : "light") + ".jpg"
                fillMode: Image.PreserveAspectCrop
                // At the size it's shown, times the screen's scale (sharp on wide and HiDPI screens).
                sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
                asynchronous: true
            }
            Rectangle {
                anchors.fill: parent
                gradient: Gradient {
                    GradientStop { position: 0.0; color: Qt.rgba(Colors.window.r, Colors.window.g, Colors.window.b, 0.0) }
                    GradientStop { position: 1.0; color: Colors.window }
                }
            }
            ColumnLayout {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Kirigami.Units.gridUnit }
                spacing: 0
                Kirigami.Heading {
                    text: home.firstRun ? "Which game is giving you trouble?" : home.games.length ? "Library" : "CachyPlay"
                    level: 1
                }
                Para {
                    visible: !home.firstRun && home.games.length > 0
                    muted: true
                    say: "CachyPlay is on for " + home.onCount + " of " + home.games.length + " " + (home.games.length === 1 ? "game" : "games") + "."
                }
            }
        }

        ColumnLayout {
            Layout.fillWidth: true
            Layout.leftMargin: Kirigami.Units.gridUnit
            Layout.rightMargin: Kirigami.Units.gridUnit
            Layout.bottomMargin: Kirigami.Units.gridUnit
            spacing: Kirigami.Units.gridUnit

            Repeater {
                model: App.keep(parent, "HomeView.qml:65", home.notices)
                Banner { required property var modelData; notice: modelData }
            }

            // No games yet (or no Steam): the rendered pebble and one line.
            ColumnLayout {
                visible: home.games.length === 0 && !!App.overview
                Layout.fillWidth: true
                Layout.topMargin: Kirigami.Units.gridUnit * 2
                spacing: Kirigami.Units.largeSpacing
                Image {
                    Layout.alignment: Qt.AlignHCenter
                    source: "qrc:/cachyplay/renders/empty-" + (Colors.dark ? "dark" : "light") + ".png"
                    sourceSize.width: Math.ceil(Kirigami.Units.gridUnit * 12 * Screen.devicePixelRatio)
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 12
                    Layout.preferredHeight: Kirigami.Units.gridUnit * 8
                    fillMode: Image.PreserveAspectFit
                }
                QQC2.Label {
                    Layout.alignment: Qt.AlignHCenter
                    color: Colors.muted
                    text: App.overview && App.overview.steam ? "Install a game in Steam, Heroic or Lutris and it appears here." : "Your games appear here once Steam is found."
                }
            }

            FirstRun { visible: home.firstRun; Layout.fillWidth: true }

            ColumnLayout {
                visible: !home.firstRun && home.games.length > 0
                Layout.fillWidth: true
                spacing: Kirigami.Units.gridUnit

                NeedsSection { title: "Needs you"; tint: Colors.bad; list: home.groups[0][2] }
                NeedsSection { title: "Testing a fix"; tint: Colors.warn; list: home.groups[1][2] }

                Kirigami.Heading { text: "This PC"; level: 2 }
                SystemCards { Layout.fillWidth: true }

                RowLayout {
                    Layout.fillWidth: true
                    Kirigami.Heading { text: "Games"; level: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }
                    // All / Working / CachyPlay on: tabs in a real tab bar (Plasma's tab style
                    // reads the bar its tabs sit in).
                    QQC2.TabBar {
                        id: filterBar
                        readonly property var filters: [["all", "All " + home.games.length], ["working", "Working " + home.groups[2][2].length], ["on", "CachyPlay on " + home.onCount]]
                        currentIndex: Math.max(0, filters.findIndex(f => f[0] === App.homeFilter))
                        Repeater {
                            model: filterBar.filters
                            QQC2.TabButton {
                                required property var modelData
                                text: modelData[1]
                                width: implicitWidth
                                onClicked: { App.homeFilter = modelData[0]; App.touch() }
                            }
                        }
                    }
                }
                TileGrid { Layout.fillWidth: true; games: home.games }
            }
        }
    }
}
