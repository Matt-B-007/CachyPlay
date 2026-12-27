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
        return Facts.railGroups(Facts.games().filter(Facts.matches))
    }
    readonly property var shownIds: {
        const out = []
        for (const g of groups) if (g[1] || otherOpen(g[2])) for (const x of g[2]) out.push(x.app_id)
        return out
    }
    /* ↑ and ↓: the next entry in the whole list, across groups, Library first. */
    function step(fromId, dir) {
        const ids = [""].concat(shownIds)
        const i = ids.indexOf(fromId)
        const next = ids[Math.max(0, Math.min(ids.length - 1, i + dir))]
        if (next === fromId) return
        if (next) App.openGame(next)
        else { App.ui.closeSettings(); App.goHome() }
        focusLater.target = next
        focusLater.start()
    }
    Timer {
        id: focusLater
        property string target: ""
        interval: 0
        onTriggered: {
            const item = rail.find(rail, target)
            if (item) item.forceActiveFocus(Qt.TabFocusReason)
        }
    }
    function find(item, id) {
        if (!item) return null
        if (item.isRailItem === true && item.appId === id) return item
        const kids = item.children || []
        for (let i = 0; i < kids.length; i++) {
            const f = find(kids[i], id)
            if (f) return f
        }
        // A ScrollView keeps its content inside its flickable's content item.
        if (item.contentItem && item.contentItem !== item) return find(item.contentItem, id)
        return null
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
            RailItem { home: true; onStepped: dir => rail.step("", dir) }
            Repeater {
                // Five groups, always: each keeps its own entries while its games don't change.
                model: 5
                ColumnLayout {
                    id: group
                    required property int index
                    readonly property string title: rail.groups[index][0]
                    readonly property string cls: rail.groups[index][1]
                    readonly property var list: App.keep(group, "list", rail.groups[index][2])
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
                                // The list's width is fixed: a long group name shortens with "…".
                                elide: Text.ElideRight
                            }
                            QQC2.Label { text: String(group.list.length); color: Colors.muted }
                        }
                    }
                    Repeater {
                        model: App.keep(parent, "Rail.qml:71", group.folded ? [] : group.list)
                        RailItem { required property var modelData; game: modelData; onStepped: dir => rail.step(appId, dir) }
                    }
                }
            }
            // A search left in the box hides games: say how many, and clear it from here.
            ColumnLayout {
                id: hiddenGames
                readonly property int all: { void App.rev; return Facts.games().length }
                readonly property int found: { void App.rev; return Facts.games().filter(Facts.matches).length }
                visible: !!App.query && found < all
                Layout.fillWidth: true
                Layout.margins: Kirigami.Units.largeSpacing
                spacing: Kirigami.Units.smallSpacing
                Para { muted: true; small: true; say: hiddenGames.found + " of " + Words.plural(hiddenGames.all, "game") + " shown" }
                NavLink { text: "Show all"; run: () => App.ui.clearSearch() }
            }
            Para {
                visible: Facts.games().filter(Facts.matches).length === 0
                Layout.margins: Kirigami.Units.largeSpacing
                muted: true
                say: Facts.games().length ? "No games match your search."
                   : App.overview && App.overview.steam ? "No installed Steam games found." : "Once Steam is found, your games appear here."
            }
        }
    }
}
