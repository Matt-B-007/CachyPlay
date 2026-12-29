// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import CachyPlay

// The top bar: CachyPlay (back to Library), the game search, Steam's state, Notices, an update
// when there is one, Help and Settings.
QQC2.ToolBar {
    id: bar
    function clearSearch() { search.text = "" }
    function focusSearch() { search.forceActiveFocus(); search.selectAll() }
    function openHelp() { helpMenu.popup(helpButton, 0, helpButton.height) }
    function openNotices() { if (noticesButton.visible) noticesPop.open() }
    function popups() { return [steamPop, noticesPop, helpMenu] }

    readonly property var notices: { void App.rev; return Notices.banners() }
    readonly property bool steamFound: !!(App.overview && App.overview.steam)
    // Green: Steam is open and CachyPlay can read it. Grey: closed (every change can be made now).
    // Amber: closing, or changes are waiting for it to close. Red: Steam not found.
    readonly property string steamState: {
        void App.rev
        const o = App.overview
        if (!o || !o.steam) return "missing"
        return (App.live && App.live.steam) || o.steam.state || (o.steam.running ? "running" : "closed")
    }
    readonly property int waiting: { void App.rev; return ((App.live && App.live.waiting) || []).length }
    readonly property string steamKind: steamState === "missing" ? "missing"
        : steamState === "closing" || (steamState === "running" && waiting) ? "busy"
        : steamState === "running" ? "open" : "closed"

    contentItem: RowLayout {
        spacing: Kirigami.Units.largeSpacing

        // Logo, name (back to Library) and version.
        RowLayout {
            spacing: Kirigami.Units.smallSpacing
            Image {
                source: "qrc:/cachyplay/logo.svg"
                sourceSize.width: Kirigami.Units.iconSizes.medium
                sourceSize.height: Kirigami.Units.iconSizes.medium
                Layout.preferredWidth: Kirigami.Units.iconSizes.medium
                Layout.preferredHeight: Kirigami.Units.iconSizes.medium
            }
            QQC2.ToolButton {
                text: "CachyPlay"
                font.weight: Font.Bold
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.15
                onClicked: { App.ui.closeSettings(); App.goHome() }
                QQC2.ToolTip.text: "Library"
                QQC2.ToolTip.visible: hovered
            }
            QQC2.Label {
                // Left out when the window is near its narrowest: the bar needs the room for Steam's
                // state (longer while changes wait) and the buttons. Settings › About has it too.
                visible: bar.width >= Kirigami.Units.gridUnit * 50
                text: App.overview && App.overview.version ? "v" + App.overview.version : ""
                color: Colors.muted
                font.pointSize: Kirigami.Theme.smallFont.pointSize
            }
        }

        Kirigami.SearchField {
            id: search
            Layout.fillWidth: true
            Layout.maximumWidth: Kirigami.Units.gridUnit * 26
            placeholderText: "Search games"
            Accessible.name: "Search games"
            // Only what reads the search (the game list and Library) updates as you type.
            onTextChanged: App.query = text.trim().toLowerCase()
            Keys.onEscapePressed: { text = ""; focus = false }
        }
        QQC2.ToolButton {
            text: "Ctrl+K"
            font.pointSize: Kirigami.Theme.smallFont.pointSize
            onClicked: App.ui.openSearch()
            QQC2.ToolTip.text: "Search everything (Ctrl+K)"
            QQC2.ToolTip.visible: hovered
        }

        Item { Layout.fillWidth: true }

        // Steam: open, closed, closing or waiting. Opens on click or tap, so it works with touch
        // and controllers too.
        QQC2.ToolButton {
            id: steamChip
            visible: !!App.overview
            onClicked: steamPop.open()
            Accessible.name: (bar.steamKind === "missing" ? "Steam not found" : bar.steamState === "running" ? "Steam is open" : bar.steamState === "closing" ? "Steam is closing" : "Steam is closed") + ". " + steamPop.who
            contentItem: RowLayout {
                spacing: Kirigami.Units.smallSpacing
                Rectangle {
                    implicitWidth: Kirigami.Units.smallSpacing * 2
                    implicitHeight: implicitWidth
                    radius: width / 2
                    color: bar.steamKind === "open" ? Colors.good : bar.steamKind === "busy" ? Colors.warn
                         : bar.steamKind === "missing" ? Colors.bad : Colors.unknown
                }
                ColumnLayout {
                    spacing: 0
                    QQC2.Label {
                        text: bar.steamKind === "missing" ? "Steam not found"
                            : bar.steamState === "closing" ? "Steam is closing…"
                            : bar.steamState === "running" ? (bar.waiting ? "Steam is open, " + bar.waiting + " waiting" : "Steam is open")
                            : "Steam is closed"
                    }
                    QQC2.Label {
                        visible: bar.steamFound
                        text: steamPop.who
                        color: Colors.muted
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                    }
                }
            }
            QQC2.Popup {
                id: steamPop
                y: steamChip.height
                width: Kirigami.Units.gridUnit * 20
                padding: Kirigami.Units.largeSpacing
                readonly property string who: {
                    void App.rev
                    const s = App.overview && App.overview.steam
                    return s ? "Signed in as " + (s.persona || "account " + s.account_id) : ""
                }
                contentItem: ColumnLayout {
                    spacing: Kirigami.Units.smallSpacing
                    Para {
                        say: bar.steamKind === "missing" ? ((App.overview && App.overview.steam_error) || "Install Steam and log in once.")
                           : bar.steamKind === "closed" ? "Steam is closed: CachyPlay can make every change right away."
                           : bar.steamKind === "busy" ? "Changes are waiting for Steam to close. They go in as soon as it does."
                           : "Steam is open and CachyPlay can read it. Fixes and your settings work right away; turning CachyPlay on or off, switching Proton and keeping a fix in Steam wait until Steam closes."
                    }
                    Para { visible: bar.steamFound; say: steamPop.who + "."; muted: true }
                    CButton {
                        visible: bar.steamFound && bar.steamKind !== "closed" && App.overview.steam.can_queue
                        text: bar.waiting && bar.steamState === "running" ? "Apply now (restarts Steam)" : "Close Steam for me"
                        run: () => { steamPop.close(); bar.waiting && bar.steamState === "running" ? App.applyNow() : App.closeSteam() }
                    }
                    CButton {
                        visible: bar.steamFound && bar.waiting > 0 && bar.steamState === "running" && App.overview.steam.can_queue
                        text: "Close Steam for me"
                        tip: "Closes it and leaves it closed; the waiting changes go in then"
                        run: () => { steamPop.close(); App.closeSteam() }
                    }
                }
            }
        }

        // Notices: everything app-wide, on every page.
        QQC2.ToolButton {
            id: noticesButton
            visible: bar.notices.length > 0
            icon.name: "notifications"
            text: "Notices " + bar.notices.length
            display: QQC2.AbstractButton.TextBesideIcon
            Accessible.name: "Notices: " + bar.notices.length
            onClicked: noticesPop.opened ? noticesPop.close() : noticesPop.open()
            Kirigami.Theme.textColor: bar.notices.some(n => n.kind === "bad") ? Colors.bad
                : bar.notices.some(n => n.kind === "warn") ? Colors.warn : Colors.text
            QQC2.Popup {
                id: noticesPop
                y: noticesButton.height
                x: noticesButton.width - width
                width: Kirigami.Units.gridUnit * 28
                height: Math.min(implicitHeight, bar.Window.height * 0.75)
                padding: Kirigami.Units.largeSpacing
                onClosed: if (bar.notices.length === 0) close()
                contentItem: QQC2.ScrollView {
                    implicitHeight: noticeColumn.implicitHeight
                    contentWidth: availableWidth
                    ColumnLayout {
                        id: noticeColumn
                        width: noticesPop.availableWidth
                        spacing: Kirigami.Units.largeSpacing
                        Kirigami.Heading { text: "Notices"; level: 2 }
                        Repeater {
                            model: App.keep(parent, "TopBar.qml:168", bar.notices)
                            Banner { required property var modelData; notice: modelData }
                        }
                        NavLink {
                            visible: App.hiddenNotices > 0
                            text: "Show dismissed notices (" + App.hiddenNotices + ")"
                            run: () => Notices.showDismissedNotices()
                        }
                    }
                }
            }
        }

        CButton {
            visible: !!(App.update && App.update.available && App.update.latest)
            kind: "primary"
            text: "Update available"
            tip: App.update && App.update.latest ? App.update.latest.tag + " is available. See what's new and update." : ""
            run: () => App.ui.openUpdateDialog({})
        }

        QQC2.ToolButton {
            id: helpButton
            icon.name: "help-contents"
            display: QQC2.AbstractButton.IconOnly
            text: "Help"
            Accessible.name: "Help"
            QQC2.ToolTip.text: "Help (F1)"
            QQC2.ToolTip.visible: hovered
            onClicked: bar.openHelp()
            QQC2.Menu {
                id: helpMenu
                QQC2.MenuItem { text: "Report a problem"; icon.name: "tools-report-bug"; onTriggered: App.ui.openReport({ appId: App.selected }) }
                QQC2.MenuItem { text: "Help a friend"; icon.name: "system-users"; onTriggered: App.ui.openFriends() }
                QQC2.MenuItem { text: "What's new"; icon.name: "view-pim-news"; onTriggered: App.ui.openWhatsNew() }
                QQC2.MenuItem { text: "Keyboard shortcuts (?)"; icon.name: "input-keyboard"; onTriggered: App.ui.openShortcuts() }
                QQC2.MenuItem { text: "Show the tour"; icon.name: "help-hint"; onTriggered: App.ui.startTour() }
                QQC2.MenuItem { text: "About"; icon.name: "help-about"; onTriggered: App.ui.openAbout() }
            }
        }
        QQC2.ToolButton {
            objectName: "settingsButton"
            icon.name: "settings-configure"
            display: QQC2.AbstractButton.IconOnly
            text: "Settings"
            Accessible.name: "Settings"
            QQC2.ToolTip.text: "Settings (Ctrl+,)"
            QQC2.ToolTip.visible: hovered
            onClicked: App.ui.openSettings("")
        }
    }
}
