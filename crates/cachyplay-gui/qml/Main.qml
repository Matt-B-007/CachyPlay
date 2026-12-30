// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import CachyPlay

// The CachyPlay window: the top bar, the game list on the left and the open game (or the
// Library) on the right; Settings in place of both. Dialogs, messages and the tour on top.
Kirigami.ApplicationWindow {
    id: win
    title: "CachyPlay"
    width: Kirigami.Units.gridUnit * 72
    height: Kirigami.Units.gridUnit * 46
    minimumWidth: Kirigami.Units.gridUnit * 46
    minimumHeight: Kirigami.Units.gridUnit * 30
    visible: true
    // CachyPlay's accent everywhere Breeze would use the desktop's: switches, checkboxes,
    // selections, focus rings and the main buttons.
    Kirigami.Theme.highlightColor: Colors.accent
    Kirigami.Theme.highlightedTextColor: Colors.accentInk
    Kirigami.Theme.focusColor: Colors.accent

    // What's in place of the games: Settings, Help a friend, or neither.
    property bool settingsOpen: false
    property bool friendsOpen: false
    onSettingsOpenChanged: if (settingsOpen) friendsOpen = false
    function showGames() { settingsOpen = false; friendsOpen = false }
    property bool padMode: false

    header: TopBar { id: topBar }

    pageStack.initialPage: Kirigami.Page {
        padding: 0
        globalToolBarStyle: Kirigami.ApplicationHeaderStyle.None
        StackLayout {
            anchors.fill: parent
            currentIndex: win.friendsOpen ? 2 : win.settingsOpen ? 1 : 0
            RowLayout {
                spacing: 0
                Rail {
                    id: rail
                    Layout.fillHeight: true
                    Layout.preferredWidth: Kirigami.Units.gridUnit * 17
                }
                Kirigami.Separator { Layout.fillHeight: true }
                Loader {
                    id: mainView
                    Layout.fillWidth: true
                    // Fills the space; its width never comes from the page inside (whose width
                    // comes from this): that circle is a binding loop.
                    Layout.preferredWidth: Kirigami.Units.gridUnit
                    Layout.fillHeight: true
                    sourceComponent: App.selected ? gameView : homeView
                }
            }
            SettingsPage { id: settingsPage }
            FriendsPage { id: friendsPage }
        }
    }

    Component { id: homeView; HomeView {} }
    Component { id: gameView; GameView {} }

    PadHints { id: padHints; visible: win.padMode }
    Toasts { id: toasts }
    AskDialog { id: ask }
    ReportDialog { id: reportDialog }
    CheckDialog { id: checkDialog }
    EndDialog { id: endDialog }
    EndWindow { id: endWindow }
    UpdateDialog { id: updateDialog }
    UninstallDialog { id: uninstallDialog }
    ShortcutsDialog { id: shortcutsDialog }
    WhatsNewDialog { id: whatsNewDialog }
    AboutDialog { id: aboutDialog }
    SearchEverything { id: searchEverything }
    Tour { id: tour }

    // A hidden text box for copying to the clipboard.
    TextEdit { id: clip; visible: false }

    /* ---------- what App.qml asks of the window ---------- */
    QtObject {
        id: ui
        function toast(text, kind, action) { return toasts.show(text, kind, action) }
        function dropToast(key) { toasts.drop(key) }
        function confirm(title, text, okLabel) { return ask.confirm(title, text, okLabel) }
        function choose(title, text, choices, cancelLabel) { return ask.choose(title, text, choices, cancelLabel || "Cancel") }
        function openReport(opts) { reportDialog.openFor(opts || {}) }
        function openEnd(q) { endDialog.openFor(q) }
        function showStart(appId, start) { win.showStart(appId, start) }
        function openCheck(appId, name) { checkDialog.openFor(appId, name) }
        /* The popup on top (for the controller), or null. */
    function topPopup() {
        const all = [tour, searchEverything, ask, endDialog, checkDialog, reportDialog, updateDialog, uninstallDialog, shortcutsDialog,
                     whatsNewDialog, aboutDialog].concat(topBar.popups())
        let top = null
        for (const p of all) if (p.opened && (!top || p.z >= top.z)) top = p
        return top
    }

    function openSettings(section) { win.openSettings(section) }
        function closeSettings() { win.showGames() }
        function clearSearch() { topBar.clearSearch() }
        function showGames() { win.showGames() }
        function openFriends() { win.openFriends() }
        function openUpdateDialog(opts) { updateDialog.openFor(opts || {}) }
        function openWhatsNew() { whatsNewDialog.openNotes() }
        function openShortcuts() { shortcutsDialog.open() }
        function openAbout() { aboutDialog.open() }
        function openSearch() { searchEverything.openFresh() }
        function openNotices() { topBar.openNotices() }
        function openUninstall() { uninstallDialog.openFresh() }
        function startTour() { tour.begin() }
        function startTourSoon() { tourSoon.start() }
        function copyText(text, done, action) { win.copyText(text, done, action) }
        function blocked() { return win.typing() || ask.visible || endDialog.visible || endWindow.visible || reportDialog.visible || checkDialog.visible || updateDialog.visible || uninstallDialog.visible }
        function happened(name, data) { win.happened(name, data) }
        function scrollTo(item) { win.scrollTo(item) }
        property alias padMode: win.padMode
    }

    Timer { id: tourSoon; interval: 600; onTriggered: tour.begin() }

    // --check-window: every page once, then close (scripts/check.sh reads what QML printed).
    Timer {
        id: walk
        property int step: 0
        interval: 1500
        repeat: true
        running: !!App.info.window_check && !!App.overview
        readonly property var steps: [
            () => { const g = Facts.games().find(Facts.needsAttention) || Facts.games()[0]; if (g) App.openGame(g.app_id) },
            () => { App.tab = "fixes"; App.touch() },
            () => { App.tab = "settings"; App.touch() },
            () => { App.tab = "history"; App.touch() },
            () => { App.tab = "overview"; App.touch() },
            () => { const g = Facts.games().find(x => Facts.railGroup(x) === 2); if (g) App.openGame(g.app_id) },
            // A change waiting for Steam to close: the switch card's "Apply now".
            () => { const g = Facts.games().find(x => !!x.waiting); if (g) App.openGame(g.app_id) },
            // A game that froze (its question about the last start), its fixes, and one being played
            // ("It's frozen: close it" and what that asks first).
            () => App.openGame("7770010"),
            () => checkDialog.openFor("7770010", "Harbor Lights"),
            () => {}, // the same, with its answer
            () => checkDialog.close(),
            () => { App.tab = "fixes"; App.touch() },
            // How its last start ended: the question, its second step, the same in its own small
            // window, and the page once the answer is that it froze (broken again, with "Fix it").
            () => { App.tab = "overview"; App.touch(); endDialog.openFor(walk.question) },
            () => { endDialog.step = "bad" },
            () => { endDialog.close(); endWindow.openFor(walk.question) },
            () => { layoutCheck.other(endWindow); endWindow.leave(); App.setRunNote("7770010", App.insights["7770010"].progress.ask.start, "froze") },
            () => { const g = Facts.games().find(x => Words.statusText(x) === "Playing now"); if (g) App.openGame(g.app_id) },
            () => { App.closeFrozen("", "a game") },
            () => { ask.close(); App.goHome() },
            () => win.openSettings(""),
            () => {
                win.openSettings("about")
                // Someone to help, for the page after this one.
                const sent = "2026/12/27 10:16:47.548, 69.00, 128.96 W, 1912 MHz, 7561 MiB, 12288 MiB\n2026/12/27 10:18:42.564, 70.22, 133.75 W, 1912 MHz, 7557 MiB, 12288 MiB\n2026/12/27 10:20:42.564, 70.22, 133.75 W, 1912 MHz, 7557 MiB, 12288 MiB\nNVIDIA GeForce RTX 3060, 620.85.02\n7.4.0-6-cachyos\nDec 27 09:37:19 kernel: NVRM: Xid (PCI:0000:06:00): 109, CTX SWITCH TIMEOUT"
                App.call("friend_new", { name: "Sam", app_id: "1240440", game: "Halo Infinite" })
                    .then(r => App.call("friend_paste", { id: r.friend.id, text: sent }))
                    .then(r => App.call("friend_test", { id: r.friend.id, test: { at: "", proton: "GE-Proton11-12", settings: "async compute on", result: "froze", minutes: 14 } }))
                    .catch(App.fail)
            },
            () => win.openFriends(),
            () => { friendsPage.v = null },
            () => { win.showGames(); searchEverything.openFresh() },
            () => { searchEverything.close(); reportDialog.openFor({ appId: Facts.games().length ? Facts.games()[0].app_id : "" }) },
            () => { reportDialog.close(); whatsNewDialog.openNotes() },
            () => { whatsNewDialog.close(); aboutDialog.open() },
            () => { aboutDialog.close(); shortcutsDialog.open() },
            () => { shortcutsDialog.close(); tour.begin() },
            () => tour.move(1),
            () => tour.finish(),
            () => {
                // Layout problems fail the check, after every page has been seen.
                if (layoutCheck.problems.length) {
                    console.warn("window check: " + layoutCheck.problems.length + " layout problem(s)")
                    Qt.exit(4)
                } else {
                    console.info("window check: done, " + layoutCheck.pressed + " buttons pressed")
                    Qt.exit(0)
                }
            }
        ]
        readonly property var question: ({ app_id: "7770010", name: "Harbor Lights", start: "", when: "Today, 9:37 PM", secs: 3000, long: true, after: "" })
        readonly property var names: ["a game's Overview", "Fixes", "Setup", "History", "Overview", "another game",
            "a game waiting for Steam", "a game that froze", "checking a game", "the finished check", "after the check", "its Fixes", "how did it end", "how did it end, step 2", "behind the small question window", "a game that is broken", "a game being played", "the question before closing a frozen game",
            "Library", "Settings", "Settings › About", "a friend's case", "Help a friend", "search", "Report a problem", "What's new", "About", "Keyboard shortcuts",
            "the tour", "the tour, step 2", "after the tour"]
        // What each page has to show, looked for once it has been seen.
        readonly property var parts: ({
            "a game's Overview": ["brief", "headline", "startBars", "undoChange", "answerEnd", "moreLinks"],
            "another game": ["headline", "startBars", "copyShare"],
            "how did it end": ["brief"],
            "a game that is broken": ["headline", "startBars", "fixIt", "link-report"],
            "a game being played": ["headline", "startBars", "closeFrozen"]
        })
        onTriggered: {
            const i = Math.min(step++, steps.length - 1)
            steps[i]()
            // Look at each page at three widths before moving on.
            if (i < names.length) {
                walk.stop()
                layoutCheck.check(names[i], () => { for (const part of parts[names[i]] || []) layoutCheck.wants(part); walk.start() })
            }
        }
    }
    LayoutCheck { id: layoutCheck; win: win }

    /* The popup on top (for the controller), or null. */
    function topPopup() {
        const all = [tour, searchEverything, ask, endDialog, checkDialog, reportDialog, updateDialog, uninstallDialog, shortcutsDialog,
                     whatsNewDialog, aboutDialog].concat(topBar.popups())
        let top = null
        for (const p of all) if (p.opened && (!top || p.z >= top.z)) top = p
        return top
    }

    /* A start's details in History, brought to the front (from the small question window). */
    function showStart(appId, start) {
        App.openRuns[start] = true
        win.show()
        win.raise()
        win.requestActivate()
        if (App.selected !== appId) App.openGame(appId)
        else showGames()
        App.tab = "history"
        App.touch()
    }

    function openFriends() {
        if (!App.overview) return
        settingsOpen = false
        friendsOpen = true
        friendsPage.opened()
    }

    function openSettings(section) {
        if (!App.overview) return
        settingsOpen = true
        settingsPage.opened(section || "")
    }

    function copyText(text, done, action) {
        clip.text = text
        clip.selectAll()
        clip.copy()
        clip.text = ""
        toasts.show(done || "Copied. Paste it into the game's Launch options in Steam.", "success", action || null)
    }

    function typing() {
        const f = win.activeFocusItem
        return !!f && (f instanceof TextInput || f instanceof TextEdit)
    }

    function happened(name, data) {
        if (name === "show") {
            // The activation token from the tray click or the menu lets KWin bring us forward.
            if (data) Backend.activation(String(data))
            win.show()
            win.raise()
            win.requestActivate()
        } else if (name === "show-game") {
            // The crash notice's "Open the game": that game's page, brought forward.
            if (data && data.token) Backend.activation(String(data.token))
            win.show()
            win.raise()
            win.requestActivate()
            if (data && data.app_id) App.openGame(String(data.app_id))
        } else if (name === "how-ended") {
            // A game closed and only the player can tell how: in this window when it's the one in
            // use, else in a small one of its own.
            if (App.info.window_check) return
            // (Hidden in the tray, a window can still say it's active.)
            const inUse = win.active && win.visible && win.visibility !== Window.Minimized
            if (inUse && !ui.blocked()) endDialog.openFor(data)
            else endWindow.openFor(data)
        } else if (name === "how-ended-close") {
            if (endWindow.visible) endWindow.leave()
            endDialog.close()
        } else if (name === "quit") {
            Qt.quit()
        } else if (name === "pad") {
            if (App.settings.gamepad === false) return
            if (endWindow.active) endWindow.pad(String(data))
            else if (win.active) Pad.press(String(data), win)
        } else if (name === "pad-connected") {
            if (App.settings.gamepad !== false)
                toasts.show("Controller connected. D-pad moves, A chooses, B goes back. Start opens Settings.", "info", null)
        }
    }

    /* Scroll the page an item is on so it can be seen. */
    function scrollTo(item) {
        let p = item ? item.parent : null
        while (p && !(p instanceof Flickable)) p = p.parent
        if (!p) return
        const pos = item.mapToItem(p.contentItem, 0, 0)
        const margin = Kirigami.Units.gridUnit
        if (pos.y < p.contentY + margin) p.contentY = Math.max(0, pos.y - margin)
        else if (pos.y + item.height > p.contentY + p.height - margin)
            p.contentY = Math.min(p.contentHeight - p.height, pos.y + item.height - p.height + margin)
    }

    // With "keep running in the tray" on (and the tray icon showing), closing hides the window.
    onClosing: close => {
        if (!App.settings.tray || !App.settings.close_to_tray || App.info.window_check) return
        close.accepted = false
        win.hide()
        if (!App.settings.close_to_tray_told) {
            App.call("desktop_notice", { title: "CachyPlay is still running",
                body: "It's in the system tray. Click the icon to open it again; use Quit in its menu to close CachyPlay." }).catch(() => {})
            App.setAppSetting("close_to_tray_told", true)
        }
    }

    onVisibilityChanged: App.call("set_visible", { visible: win.visibility !== Window.Hidden && win.visibility !== Window.Minimized }).catch(() => {})
    onActiveChanged: {
        App.call("set_focused", { focused: win.active }).catch(() => {})
        if (win.active) App.catchUp()
    }
    onActiveFocusItemChanged: if (!win.typing()) App.catchUp()

    /* ---------- keyboard ---------- */
    Shortcut { sequence: "Ctrl+K"; onActivated: searchEverything.openFresh() }
    Shortcut { sequence: "Ctrl+,"; onActivated: win.openSettings("") }
    // Ctrl+Q once only: two shortcuts on the same keys cancel each other out.
    Shortcut { sequence: StandardKey.Quit; context: Qt.ApplicationShortcut; onActivated: Qt.quit() }
    Shortcut { sequence: "F1"; onActivated: topBar.openHelp() }
    Shortcut { sequence: "?"; enabled: !win.typing(); onActivated: shortcutsDialog.open() }
    Shortcut { sequence: "/"; enabled: !win.typing(); onActivated: { win.showGames(); topBar.focusSearch() } }
    Shortcut {
        sequence: "Esc"
        enabled: !win.typing() || win.settingsOpen || win.friendsOpen
        onActivated: {
            if (tour.active) tour.finish()
            else if (win.settingsOpen || win.friendsOpen) win.showGames()
        }
    }

    // A mouse click or a key press takes over from the controller: its focus ring goes.
    TapHandler { onTapped: win.padMode = false; gesturePolicy: TapHandler.DragThreshold }

    Component.onCompleted: {
        App.ui = ui
        App.start()
    }
}
