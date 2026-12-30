// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Ctrl+K: search games, fixes, settings and actions. Matches in order: the name typed exactly,
// then names that start with it, then names with a word that starts with it, then the rest.
QQC2.Popup {
    id: pop
    parent: QQC2.Overlay.overlay
    x: parent ? (parent.width - width) / 2 : 0
    y: Kirigami.Units.gridUnit * 4
    width: Math.min(Kirigami.Units.gridUnit * 34, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 600)
    modal: true
    padding: Kirigami.Units.largeSpacing
    property var items: []
    property var shown: []
    property int index: 0

    readonly property var sections: [
        ["general", "General", "tray icon notifications question how did it end closes ask new games install auto turn on automatically"],
        ["compat", "Steam compatibility tool", "compatibility tool proton switch steam restart experimental"],
        ["appearance", "Appearance", "theme dark light system colours big screen mode controller gamepad tv big picture larger"],
        ["updates", "Updates", "stable beta channel check version go back previous rollback daily automatic fix files"],
        ["privacy", "Privacy", "protondb rating bug reports saved files"],
        ["pc", "PC check", "problems driver kernel nvidia amd vulkan health"],
        ["obs", "OBS game capture", "record recording stream streaming obs-vkcapture"],
        ["kept", "Your game settings", "launch options export keep copy backup desktop save"],
        ["advanced", "Advanced", "self-test test setup restore all games reset undo everything"],
        ["about", "About and uninstall", "version remove delete licence credits"]
    ]

    function openFresh() {
        items = build()
        field.text = ""
        index = 0
        rank()
        open()
        field.forceActiveFocus()
    }

    function build() {
        const out = []
        for (const g of Facts.games()) {
            const id = g.app_id
            out.push({ kind: "Game", label: g.name, words: g.name + " " + id, run: () => App.openGame(id) })
        }
        const ins = Facts.insightsFor(App.selected)
        const game = App.detail && App.detail.summary
        for (const sug of (ins && ins.suggestions) || []) {
            out.push({ kind: "Fix", label: sug.title + (game ? " (" + game.name + ")" : ""), words: "fix " + sug.title,
                       run: () => { App.ui.showGames(); App.tab = "fixes"; App.touch() } })
        }
        for (const sec of sections) {
            const id = sec[0]
            out.push({ kind: "Settings", label: sec[1], words: "settings " + sec[1] + " " + sec[2], run: () => App.ui.openSettings(id) })
        }
        const home = App.detail && App.detail.fix_home
        const sel = App.selected
        const actions = [["Library", "home all games overview", () => { App.ui.closeSettings(); App.goHome() }]]
        if (sel && home && !home.in_steam && Facts.isWorking(sel))
            actions.push(["Keep this fix in Steam (" + game.name + ")", "launch options without cachyplay", () => { App.ui.closeSettings(); App.keepInSteam(sel, true) }])
        if (sel && game)
            actions.push(["Check this game (" + game.name + ")", "diagnose everything find out what's wrong information", () => { App.ui.closeSettings(); App.ui.openCheck(sel, game.name) }])
        actions.push(["Report a problem", "bug report send", () => App.ui.openReport({ appId: sel })],
                     ["Help a friend", "friend someone else pc diagnose logs paste report", () => App.ui.openFriends()],
                     ["Check for updates", "update new version", () => { App.ui.openSettings("updates"); App.checkUpdates(false) }],
                     ["Run the PC check", "problems", () => { App.ui.openSettings("pc"); App.runPcCheck() }],
                     ["Close Steam for me", "steam exit quit", App.closeSteam],
                     ["Open Steam", "steam start", App.openSteam],
                     ["Show the tour", "help tour guide", () => App.ui.startTour()],
                     ["Keyboard shortcuts", "keys help", () => App.ui.openShortcuts()],
                     ["What's new", "changes release notes", () => App.ui.openWhatsNew()],
                     ["About CachyPlay", "version", () => App.ui.openAbout()],
                     ["Quit CachyPlay", "exit close", () => Qt.quit()])
        for (const a of actions) out.push({ kind: "Action", label: a[0], words: a[0] + " " + a[1], run: a[2] })
        return out
    }

    function rank() {
        const q = field.text.trim().toLowerCase()
        const words = q.split(/\s+/).filter(Boolean)
        const score = it => {
            const l = it.label.toLowerCase()
            if (!q) return 3
            if (l === q) return 0
            if (l.startsWith(q)) return 1
            if (l.split(/[^a-z0-9]+/).some(w => w.startsWith(words[0]))) return 2
            return 3
        }
        shown = items.map((it, i) => ({ it: it, i: i }))
            .filter(x => words.every(w => x.it.words.toLowerCase().indexOf(w) >= 0))
            .sort((a, b) => score(a.it) - score(b.it) || a.i - b.i)
            .map(x => x.it).slice(0, 12)
        index = Math.min(index, Math.max(0, shown.length - 1))
    }

    function runAt(i) {
        const it = shown[i]
        close()
        if (it) it.run()
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.smallSpacing
        Kirigami.SearchField {
            id: field
            Layout.fillWidth: true
            placeholderText: "Search games, fixes, settings and actions"
            Accessible.name: placeholderText
            onTextChanged: { pop.index = 0; pop.rank() }
            Keys.onDownPressed: pop.index = (pop.index + 1) % Math.max(1, pop.shown.length)
            Keys.onUpPressed: pop.index = (pop.index - 1 + pop.shown.length) % Math.max(1, pop.shown.length)
            Keys.onReturnPressed: pop.runAt(pop.index)
            Keys.onEnterPressed: pop.runAt(pop.index)
        }
        Repeater {
            model: pop.shown
            QQC2.ItemDelegate {
                required property var modelData
                required property int index
                Layout.fillWidth: true
                // The chosen row: a light orange tint, so its text stays readable.
                background: Rectangle { color: index === pop.index ? Colors.selected : "transparent"; radius: Kirigami.Units.cornerRadius }
                onHoveredChanged: if (hovered) pop.index = index
                onClicked: pop.runAt(index)
                contentItem: RowLayout {
                    // As wide as the longest kind in this font, so rows line up and it never runs
                    // into the name beside it.
                    QQC2.Label {
                        id: kindText
                        text: modelData.kind
                        color: Colors.muted
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        TextMetrics { id: longestKind; font: kindText.font; text: "Settings" }
                        Layout.preferredWidth: Math.ceil(Math.max(Kirigami.Units.gridUnit * 4, longestKind.advanceWidth, implicitWidth)) + Kirigami.Units.smallSpacing
                    }
                    QQC2.Label { text: Words.possessives(modelData.label); color: Colors.text; elide: Text.ElideRight; Layout.fillWidth: true }
                }
            }
        }
        Para { visible: pop.shown.length === 0; muted: true; say: "Nothing matches. Try a game's name, a setting, or words like \"update\" or \"report\"." }
    }
}
