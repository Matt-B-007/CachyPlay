// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The game list: Library, then Needs you, Testing a fix, Working, Started not sure yet, and Other
// games (folded unless opened, searched, or the open game is in it).
Rectangle {
    id: rail
    color: Colors.window
    objectName: "rail"
    readonly property var groups: {
        void App.rev
        return App.railGroups(App.games().filter(App.matches))
    }
    readonly property var shownIds: {
        const out = []
        for (const g of groups) if (g[1] || otherOpen(g[2])) for (const x of g[2]) out.push(x.app_id)
        return out
    }
    function otherOpen(list) {
        return App.otherOpen || !!App.query || list.some(g => g.app_id === App.selected)
    }
    QQC2.ScrollView {
        anchors.fill: parent
        contentWidth: availableWidth
        ColumnLayout {
            width: rail.width
            spacing: 0
            RailItem { home: true }
            Repeater {
                model: rail.groups
                ColumnLayout {
                    id: group
                    required property var modelData
                    readonly property string title: modelData[0]
                    readonly property string cls: modelData[1]
                    readonly property var list: modelData[2]
                    readonly property bool folded: cls === "" && !rail.otherOpen(list)
                    visible: list.length > 0
                    spacing: 0
                    Layout.fillWidth: true
                    // "Other games" can be most of a big library: a heading that folds.
                    QQC2.ItemDelegate {
                        Layout.fillWidth: true
                        Layout.topMargin: Kirigami.Units.largeSpacing
                        enabled: group.cls === ""
                        onClicked: { App.otherOpen = group.folded; App.touch() }
                        Accessible.name: group.title + ", " + group.list.length
                        contentItem: RowLayout {
                            Kirigami.Icon {
                                visible: group.cls === ""
                                source: group.folded ? "arrow-right" : "arrow-down"
                                implicitWidth: Kirigami.Units.iconSizes.small
                                implicitHeight: implicitWidth
                            }
                            QQC2.Label {
                                text: group.title
                                font.weight: Font.DemiBold
                                color: group.cls === "attention" ? Colors.bad
                                     : group.cls === "testing" ? Colors.warn
                                     : group.cls === "working" ? Colors.good : Colors.muted
                                Layout.fillWidth: true
                            }
                            QQC2.Label { text: String(group.list.length); color: Colors.muted }
                        }
                    }
                    Repeater {
                        model: group.folded ? [] : group.list
                        RailItem { required property var modelData; game: modelData }
                    }
                }
            }
            Para {
                visible: App.games().filter(App.matches).length === 0
                Layout.margins: Kirigami.Units.largeSpacing
                muted: true
                say: App.games().length ? "No games match your search."
                   : App.overview && App.overview.steam ? "No installed Steam games found." : "Once Steam is found, your games appear here."
            }
        }
    }
}
