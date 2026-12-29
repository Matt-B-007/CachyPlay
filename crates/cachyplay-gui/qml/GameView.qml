// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A game's page: the header with the CachyPlay switch, the progress track, and the tabs.
QQC2.ScrollView {
    id: view
    objectName: "gameView"
    contentWidth: availableWidth
    // A scrolling page's natural width is "content width + padding", and its content width is its
    // own width: so it doesn't have one of its own. Set, so the window never sizes it by itself.
    implicitWidth: Kirigami.Units.gridUnit * 20
    readonly property var d: { void App.rev; return App.detail }
    readonly property var listed: { void App.rev; return Facts.gameById(App.selected) }
    readonly property var ins: { void App.rev; return Facts.insightsFor(App.selected) }
    readonly property bool ready: !!d && !!d.summary
    // Changes waiting for Steam: Library has the notice, the game it's about has it on its switch
    // card with the same button, and the top bar says how many wait on every page.
    readonly property var notices: { void App.rev; return Notices.banners().filter(b => !b.noticeOnly && b.id !== "waiting") }
    readonly property var tabs: [["overview", "Overview"], ["fixes", "Fixes"], ["settings", "Setup"], ["history", "History"]]

    // The full header and the progress track are Overview's; the other tabs get one slim line.
    readonly property bool slim: { void App.rev; return App.tab !== "overview" }

    function nextTab(step) {
        const i = tabs.findIndex(t => t[0] === App.tab)
        App.tab = tabs[(i + step + tabs.length) % tabs.length][0]
        App.touch()
    }

    // Opening another game starts at the top.
    Connections {
        target: App
        function onSelectedChanged() { view.contentItem.contentY = 0 }
    }

    ColumnLayout {
        width: view.availableWidth
        spacing: Kirigami.Units.gridUnit

        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.gridUnit
            spacing: Kirigami.Units.gridUnit

            Repeater {
                model: App.keep(parent, "GameView.qml:42", view.notices)
                Banner { required property var modelData; notice: modelData }
            }

            Para {
                visible: !!view.d && !!view.d.error
                say: view.d && view.d.error ? view.d.error : ""
            }

            GameHead {
                id: head
                slim: view.slim
                visible: !!view.listed
                Layout.fillWidth: true
                d: view.ready ? view.d : null
                listed: view.listed
                ins: view.ins
            }

            TrackView {
                visible: view.ready && !!view.ins && !view.slim
                Layout.fillWidth: true
                d: view.ready ? view.d : null
                ins: view.ins
            }

            QQC2.TabBar {
                id: tabBar
                visible: view.ready
                objectName: "tabs"
                Layout.fillWidth: true
                currentIndex: Math.max(0, view.tabs.findIndex(t => t[0] === App.tab))
                Repeater {
                    model: view.tabs
                    QQC2.TabButton {
                        required property var modelData
                        objectName: "tab-" + modelData[0]
                        readonly property var list: { void App.rev; return Facts.suggestionsFor(App.selected) }
                        text: modelData[1] + (modelData[0] === "fixes" && list && list.length && Facts.needsFixing(App.selected) && !(view.ins && Facts.testingStage(view.ins.progress)) ? "  " + list.length : "")
                        onClicked: { App.tab = modelData[0]; App.touch() }
                    }
                }
                Keys.onLeftPressed: view.nextTab(-1)
                Keys.onRightPressed: view.nextTab(1)
            }

            Loader {
                visible: view.ready
                Layout.fillWidth: true
                active: view.ready
                sourceComponent: App.tab === "fixes" ? fixesTab : App.tab === "settings" ? setupTab : App.tab === "history" ? historyTab : overviewTab
            }

            // Loading: the outlines of what's coming.
            Repeater {
                model: view.ready ? 0 : 2
                Card { Layout.preferredHeight: Kirigami.Units.gridUnit * 6; QQC2.BusyIndicator { running: true } }
            }
        }
    }

    Component { id: overviewTab; OverviewTab { d: view.d; ins: view.ins } }
    Component { id: fixesTab; FixesTab { d: view.d; ins: view.ins } }
    Component { id: setupTab; SetupTab { d: view.d; ins: view.ins } }
    Component { id: historyTab; HistoryTab { d: view.d; ins: view.ins } }
}
