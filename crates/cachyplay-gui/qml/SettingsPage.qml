// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Settings, in place of the games: sections on the left, all of them in one scrolling page.
Item {
    id: page
    property var obs: null
    property var fixFiles: null
    property var compat: null
    property var kept: null
    property string keptError: ""
    property var reports: null
    property string reportsError: ""
    property var selfTest: []
    readonly property var o: { void App.rev; return App.overview || {} }
    readonly property string blocked: { void App.rev; return Facts.editBlocked() }
    readonly property var st: { void App.rev; return App.settings }
    readonly property var u: { void App.rev; return App.update }
    readonly property var sections: [["general", "General"], ["appearance", "Appearance"], ["updates", "Updates"], ["privacy", "Privacy"],
        ["pc", "PC check"], ["obs", "OBS game capture"], ["kept", "Your game settings"], ["compat", "Compatibility tool"],
        ["advanced", "Advanced"], ["about", "About and uninstall"]]
    // The first four are what most people come for; the rest fold under "More settings".
    readonly property int always: 4
    property bool more: false

    function opened(section) {
        refresh()
        if (!App.update) App.checkUpdates(false)
        if (!App.pcCheck) App.runPcCheck()
        scroller.contentItem.contentY = 0
        if (section) jumpLater.section = section, jumpLater.start()
    }
    Timer { id: jumpLater; property string section: ""; interval: 60; onTriggered: page.jump(section) }

    function jump(section) {
        if (!more && sections.findIndex(s => s[0] === section) >= always) {
            more = true
            jumpLater.section = section
            jumpLater.start()
            return
        }
        for (let i = 0; i < blocks.count; i++) {
            const b = blocks.itemAt(i)
            if (b && b.key === section) { scroller.contentItem.contentY = Math.min(b.y, Math.max(0, scroller.contentItem.contentHeight - scroller.height)); return }
        }
    }

    function refresh() {
        App.call("obs_settings").then(v => page.obs = v, () => {})
        App.call("fix_files_status").then(v => page.fixFiles = v, () => {})
        App.call("compat_tool_state").then(v => page.compat = v, () => {})
        App.call("game_settings_all").then(v => { page.kept = v; page.keptError = "" }, e => page.keptError = String(e))
        App.call("saved_reports").then(v => { page.reports = v; page.reportsError = "" }, e => page.reportsError = String(e))
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0
        // The sections.
        ColumnLayout {
            Layout.preferredWidth: Kirigami.Units.gridUnit * 12
            Layout.maximumWidth: Kirigami.Units.gridUnit * 12
            Layout.fillWidth: false
            Layout.fillHeight: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: 0
            CButton { icon.name: "go-previous"; text: "Back to games"; tip: "Back to games (Esc)"; run: () => App.ui.closeSettings(); Layout.bottomMargin: Kirigami.Units.largeSpacing }
            Repeater {
                model: page.sections
                QQC2.ItemDelegate {
                    required property var modelData
                    required property int index
                    visible: index < page.always || page.more
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 12
                    text: modelData[1]
                    onClicked: page.jump(modelData[0])
                }
            }
            QQC2.ItemDelegate {
                visible: !page.more
                Layout.preferredWidth: Kirigami.Units.gridUnit * 12
                text: "More settings"
                icon.name: "arrow-right"
                onClicked: page.jump(page.sections[page.always][0])
            }
            Item { Layout.fillHeight: true }
        }
        Kirigami.Separator { Layout.fillHeight: true }

        QQC2.ScrollView {
            id: scroller
            Layout.fillWidth: true
            Layout.preferredWidth: Kirigami.Units.gridUnit // fills; not sized by itself (no loop)
            Layout.fillHeight: true
            contentWidth: availableWidth
            ColumnLayout {
                width: scroller.availableWidth
                spacing: Kirigami.Units.gridUnit
                Kirigami.Heading { text: "Settings"; level: 1; Layout.margins: Kirigami.Units.gridUnit; Layout.bottomMargin: 0 }
                Repeater {
                    id: blocks
                    model: [general, appearance, updates, privacy, pc, obsSection, keptSection, compatSection, advanced, about]
                    Loader {
                        required property var modelData
                        required property int index
                        readonly property string key: page.sections[index][0]
                        visible: index < page.always || page.more
                        Layout.fillWidth: true
                        Layout.leftMargin: Kirigami.Units.gridUnit
                        Layout.rightMargin: Kirigami.Units.gridUnit
                        sourceComponent: modelData
                    }
                }
                ColumnLayout {
                    visible: !page.more
                    Layout.fillWidth: true
                    Layout.leftMargin: Kirigami.Units.gridUnit
                    Layout.rightMargin: Kirigami.Units.gridUnit
                    spacing: Kirigami.Units.smallSpacing
                    CButton { text: "More settings"; icon.name: "arrow-down"; run: () => { page.more = true } }
                    Para { muted: true; small: true; say: "PC check, OBS game capture, your game settings, the compatibility tool, self-test, and uninstall." }
                }
                Item { Layout.preferredHeight: Kirigami.Units.gridUnit * 4 }
            }
        }
    }

    component Section: Card {
        Layout.fillWidth: true
    }
    component Check: QQC2.CheckBox {
        Layout.fillWidth: true
        contentItem: Para { say: parent.text; leftPadding: parent.indicator.width + parent.spacing }
    }
    component CheckList: ColumnLayout {
        property var checks: []
        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing
        Repeater {
            model: App.keep(parent, "SettingsPage.qml:115", App.sortChecks(parent.checks))
            RowLayout {
                required property var modelData
                readonly property var c: modelData
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                Pill { text: Words.levelText[c.level]; tint: Colors.level(c.level); strong: true; Layout.alignment: Qt.AlignTop }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing
                    Para { say: c.level === "ok" ? c.title + " — " + c.detail : c.title; strong: c.level !== "ok" }
                    Para { visible: c.level !== "ok"; say: c.detail }
                    RowLayout {
                        visible: !!c.command
                        Layout.fillWidth: true
                        CodeText { text: c.command || "" }
                        CButton { text: "Copy"; run: () => App.ui.copyText(c.command, "Copied. Paste it into a terminal.") }
                    }
                    CButton { visible: c.action === "delete_proton_logs"; text: "Delete them"; run: () => App.deleteProtonLogs() }
                }
            }
        }
    }

    Component {
        id: general
        Section {
            title: "General"
            Check { text: "Turn CachyPlay on for games I install from now on"; checked: !!page.st.auto_on_new; onToggled: App.setAppSetting("auto_on_new", checked) }
            Para { muted: true; say: "CachyPlay then adds a new game's fixes (and any heads-up fix you accept) from its very first start, without you turning its switch on. It changes the new game's launch options in Steam (waiting for Steam to close if it's open). Games you already have are left as they are." }
            Check { text: "Show CachyPlay's status in the system tray"; checked: !!page.st.tray; onToggled: App.setAppSetting("tray", checked) }
            Para { muted: true; say: "The tray icon lights up while a game runs, gets an amber dot while a fix is being tested or an update is ready, and a red dot after a crash. On or off, a crash also brings a desktop notification that names the game and the next step; clicking it opens the game." }
            Check {
                text: "Keep CachyPlay running in the tray when I close the window"
                checked: !!page.st.close_to_tray
                enabled: !!page.st.tray
                onToggled: App.setAppSetting("close_to_tray", checked)
            }
            Para {
                muted: true
                say: page.st.tray ? "Closing the window then hides it; click the tray icon to open it again, and use Quit in the icon's menu (or Ctrl+Q) to close CachyPlay."
                                  : "Needs the tray icon: turn that on first."
            }
            CButton {
                text: "Show dismissed notices"
                enabled: Object.keys(page.o.dismissed || {}).length > 0
                run: () => Notices.showDismissedNotices().then(() => App.toast("Dismissed notices are back under Notices."))
            }
            Para { muted: true; say: "A dismissed notice comes back by itself when something new happens, such as a newer GE-Proton." }
        }
    }

    Component {
        id: appearance
        Section {
            title: "Appearance"
            RowLayout {
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                Repeater {
                    model: [["system", "System", "Follows your desktop's light or dark setting."], ["dark", "Dark", "Easy on the eyes at night."], ["light", "Light", "For bright rooms."]]
                    QQC2.RadioButton {
                        required property var modelData
                        Layout.fillWidth: true
                        checked: (page.st.theme || "system") === modelData[0]
                        onToggled: if (checked) App.setAppSetting("theme", modelData[0])
                        contentItem: ColumnLayout {
                            spacing: 0
                            Para { say: parent.parent.modelData[1]; strong: true; leftPadding: parent.parent.indicator.width + parent.parent.spacing }
                            Para { say: parent.parent.modelData[2]; muted: true; small: true; leftPadding: parent.parent.indicator.width + parent.parent.spacing }
                        }
                    }
                }
            }
            Check { text: "Big-screen mode: everything larger, for the TV or Steam Big Picture (after a restart)"; checked: !!page.st.big_screen; onToggled: App.setAppSetting("big_screen", checked) }
            Check {
                text: "Move around with a controller when one is connected: D-pad or stick moves, A chooses, B goes back, X Library, Y report a problem, LB/RB previous or next game, LT/RT tabs, Start Settings, Back Notices"
                checked: page.st.gamepad !== false
                onToggled: App.setAppSetting("gamepad", checked)
            }
        }
    }

    Component {
        id: updates
        Section {
            title: "Updates"
            RowLayout {
                Layout.fillWidth: true
                Repeater {
                    model: [["stable", "Stable", "Finished releases. Recommended."], ["beta", "Beta", "New features sooner. Might have rough edges."]]
                    QQC2.RadioButton {
                        required property var modelData
                        Layout.fillWidth: true
                        checked: !!page.u && page.u.channel === modelData[0]
                        onToggled: if (checked) App.setChannel(modelData[0])
                        contentItem: ColumnLayout {
                            spacing: 0
                            Para { say: parent.parent.modelData[1]; strong: true; leftPadding: parent.parent.indicator.width + parent.parent.spacing }
                            Para { say: parent.parent.modelData[2]; muted: true; small: true; leftPadding: parent.parent.indicator.width + parent.parent.spacing }
                        }
                    }
                }
            }
            UpdateLine { id: line; u: page.u }
            Para { muted: true; say: App.checkingUpdates ? "" : page.u && page.u.last_checked ? "Last checked " + Words.when(page.u.last_checked) + "." : "Not checked yet." }
            Para {
                muted: true
                say: !page.fixFiles ? "" : page.fixFiles.downloaded
                    ? "Fix files: pack " + page.fixFiles.downloaded.number + " (" + Words.plural(page.fixFiles.downloaded.games, "game") + "), downloaded " + Words.monthDay(page.fixFiles.downloaded.installed_at) + ". Newer than the " + page.fixFiles.bundled + " built in."
                    : "Fix files: the ones built into this version (" + page.fixFiles.bundled + "). Newer signed fix packs are downloaded with the daily update check."
            }
            Flow {
                Layout.fillWidth: true
                Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                spacing: Kirigami.Units.smallSpacing
                CButton { visible: line.action !== null; kind: "primary"; text: line.actionLabel; run: () => line.action() }
                CButton { text: "Check now"; run: () => App.checkUpdates(false) }
                CButton { visible: !!page.u && !!page.u.can_roll_back; text: "Go back to the previous version"; run: () => App.rollBack() }
            }
            Check { text: "Check for a new version once a day"; checked: page.st.daily_check !== false; onToggled: App.setAppSetting("daily_check", checked) }
        }
    }

    Component {
        id: privacy
        Section {
            title: "Privacy"
            Para { say: "CachyPlay works offline. The only things it ever sends: checking GitHub for updates (no personal details), and, if you turn it on below, asking ProtonDB how well a game runs for other players (only the game's number is sent). Nothing else leaves your PC, and bug reports stay on it until you share them." }
            Check { text: "Show each game's ProtonDB rating"; checked: !!page.st.protondb; onToggled: App.setAppSetting("protondb", checked) }
            Kirigami.Heading { text: "Bug reports you saved"; level: 4 }
            Para { visible: !!page.reportsError; say: page.reportsError }
            Para { visible: !!page.reports && page.reports.length === 0; muted: true; say: "No bug reports saved yet. Help › Report a problem saves one to your Desktop." }
            Repeater {
                model: App.keep(parent, "SettingsPage.qml:237", page.reports || [])
                RowLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Para { say: modelData.game || (modelData.app_id ? "Game " + modelData.app_id : "General report"); strong: true }
                        Para { muted: true; small: true; say: "Saved " + Words.when(modelData.created) + ", " + modelData.size_kb + " KB" }
                    }
                    CButton { text: "Show in folder"; run: () => App.openFolder(modelData.path) }
                }
            }
        }
    }

    Component {
        id: pc
        Section {
            title: "PC check"
            Para { say: "The things that most often stop games on Linux. Nothing is changed unless you press a button; where something needs fixing, there's a command to copy." }
            CheckList { checks: App.pcCheck || [] }
            CButton { text: "Check again"; run: () => App.runPcCheck() }
        }
    }

    Component {
        id: obsSection
        Section {
            title: "OBS game capture"
            Para { say: "Starts games through obs-gamecapture, so OBS's Game Capture source records just the game instead of your whole screen. You can also turn it on for one game in that game's Setup tab." }
            Check {
                text: "Use it for every game CachyPlay is on for"
                checked: !!page.obs && page.obs.all
                onToggled: App.call("set_obs_all", { on: checked }).then(m => App.toast(m, "success"), App.fail).then(() => { page.refresh(); if (App.selected) App.showGame(App.selected, true) })
            }
            Para { visible: !!page.obs && page.obs.installed; color: Colors.good; say: "obs-gamecapture is installed." }
            InstallNote {
                visible: !!page.obs && !page.obs.installed
                what: "obs-gamecapture isn't installed. Install it in a terminal:"
                command: page.obs ? page.obs.install_command || "" : ""
            }
        }
    }

    Component {
        id: keptSection
        Section {
            title: "Your game settings"
            Para { say: "What CachyPlay applies to each game, written as Steam launch options. Paste a line into the game's Properties → Launch options in Steam to keep it without CachyPlay." }
            Para { visible: !!page.keptError; say: page.keptError }
            Para { visible: !!page.kept && page.kept.length === 0; muted: true; say: "No game has CachyPlay settings yet. Turn CachyPlay on for a game or apply a suggested fix." }
            Repeater {
                model: App.keep(parent, "SettingsPage.qml:290", page.kept || [])
                ColumnLayout {
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing
                    RowLayout {
                        Para { say: modelData.name; strong: true }
                        CButton { text: "Copy"; run: () => App.ui.copyText(modelData.launch_options) }
                    }
                    CodeText { text: modelData.launch_options }
                    Repeater {
                        model: App.keep(parent, "SettingsPage.qml:301", modelData.settings)
                        Para { required property var modelData; muted: true; small: true; say: modelData.label + " (" + modelData.source + "): " + modelData.why }
                    }
                }
            }
            CButton {
                text: "Save a copy to Desktop"
                enabled: !!page.kept && page.kept.length > 0
                run: () => App.call("export_settings").then(path => App.toast("Saved " + path.split("/").pop(), "success", { label: "Show in folder", run: () => App.openFolder(path) }), App.fail)
            }
        }
    }

    Component {
        id: compatSection
        Section {
            title: "Steam compatibility tool (experimental)"
            Check {
                text: "Add CachyPlay to Steam's compatibility tools"
                checked: !!page.compat && page.compat.on && page.compat.installed
                onToggled: App.call("set_compat_tool", { on: checked }).then(m => App.toast(m, "success"), App.fail).then(() => page.refresh())
            }
            Para { muted: true; say: "CachyPlay then appears in a game's Properties > Compatibility menu next to Proton. Picking it there turns CachyPlay on for that game without closing Steam, and CachyPlay chooses which Proton runs it, so switching Proton is instant too. Steam needs one restart to list it. Windows games only; launch options keep working for everything else." }
            Para {
                visible: !!page.compat && page.compat.installed
                muted: true
                say: !page.compat ? "" : page.compat.games.length ? "Games set to CachyPlay in Steam: " + page.compat.games.join(", ") + "."
                    : "No game is set to it yet. In Steam: right-click a game > Properties > Compatibility > CachyPlay (after restarting Steam once)."
            }
        }
    }

    Component {
        id: advanced
        Section {
            title: "Advanced"
            Kirigami.Heading { text: "Self-test"; level: 4 }
            Para { say: "Checks CachyPlay's own setup: where it's installed, and that Steam can find it." }
            CheckList { checks: page.selfTest }
            CButton { text: "Test CachyPlay's setup"; run: () => App.call("self_test").then(l => page.selfTest = l, App.fail) }
            Kirigami.Heading { text: "Restore all games"; level: 4 }
            Para { say: "Turns CachyPlay off for every game, on every Steam account, and puts their launch options back. Your own options stay." }
            CButton {
                text: "Restore all games"
                enabled: !page.blocked
                tip: page.blocked
                run: () => App.ui.confirm("Restore all games?", "CachyPlay will be turned off for every game and their launch options put back. Your own options stay.", "Restore all games").then(ok => {
                    if (!ok) return
                    App.call("restore_all").then(lines => App.toast(lines.length ? "Restored " + Words.plural(lines.length, "game") + "." : "Nothing to restore.", "success"), App.fail).then(() => App.load())
                })
            }
        }
    }

    Component {
        id: about
        Section {
            title: "About & uninstall"
            Image {
                Layout.fillWidth: true
                Layout.preferredHeight: width / 5
                source: "qrc:/cachyplay/renders/about-" + (Colors.dark ? "dark" : "light") + ".jpg"
                fillMode: Image.PreserveAspectCrop
                Layout.preferredWidth: 0
                sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
            }
            GridLayout {
                columns: 2
                columnSpacing: Kirigami.Units.gridUnit
                Layout.fillWidth: true
                QQC2.Label { text: "Version"; color: Colors.muted }
                Para { say: page.o.version || "" }
                QQC2.Label { text: "Installed at"; color: Colors.muted }
                Para { say: page.o.installed_cli || "Not installed yet" }
                QQC2.Label { text: "Steam"; color: Colors.muted }
                Para { say: page.o.steam ? page.o.steam.root : "Not found" }
                QQC2.Label { text: "Games turned on"; color: Colors.muted }
                Para { say: String((page.o.games || []).filter(g => g.enabled).length) }
            }
            Para { muted: true; say: "CachyPlay is made by Matt-B-007 and is free software under the GPL-3.0-or-later licence. Its window uses Qt, Kirigami and Breeze from KDE; its artwork is rendered in Blender." }
            Card {
                edge: Colors.bad
                title: "Uninstall"
                Para { say: "Puts every game back the way it was, then removes CachyPlay." }
                CButton { kind: "danger"; text: "Uninstall CachyPlay…"; enabled: !page.blocked; tip: page.blocked; run: () => App.ui.openUninstall() }
            }
        }
    }
}
