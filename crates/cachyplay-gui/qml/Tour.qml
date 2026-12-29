// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The first-run tour (new installs only; replay from Help): five steps, each pointing at a part
// of the window with an outline.
QQC2.Popup {
    id: tour
    parent: QQC2.Overlay.overlay
    width: Kirigami.Units.gridUnit * 22
    padding: Kirigami.Units.gridUnit
    modal: false
    closePolicy: QQC2.Popup.CloseOnEscape
    property int step: -1
    readonly property bool active: step >= 0
    property Item target: null
    readonly property var steps: [
        ["rail", "Your games", "Grouped as Needs you, Testing a fix, Working, Started, not sure yet, and Other games (not played yet). Green runs fine (with or without a fix), amber is testing a fix, red isn't working, grey isn't known yet. Library at the top shows everything at a glance."],
        ["switchCard", "The CachyPlay switch", "Turns CachyPlay on or off for this game. It's the one place to do that, and turning it off puts Steam's launch options back."],
        ["brief", "What happened, why, what to do", "For the game you pick: what happened, why, and the next step, with one main button. When a game works with a fix, this shows where the fix lives and can keep it in Steam."],
        ["tab-fixes", "The Fixes tab", "Every suggestion, ruled-out tries, and what's applied right now with an Undo button for each."],
        ["settingsButton", "Settings", "Updates, the PC check, appearance and privacy. Help (?) has bug reports, shortcuts and this tour. Press Ctrl+K any time to search everything."]
    ]

    function find(item, name) {
        if (!item) return null
        if (item.objectName === name && item.visible) return item
        const kids = item.children || []
        for (let i = 0; i < kids.length; i++) {
            const f = find(kids[i], name)
            if (f) return f
        }
        return null
    }

    function begin() {
        App.ui.closeSettings()
        App.tab = "overview"
        App.touch()
        // Steps 2 to 4 point at a game's page, so the tour opens one (the window starts on Library).
        const games = Facts.games()
        if (!App.selected && games.length) {
            const pick = games.find(Facts.needsAttention) || games.find(g => g.enabled) || games[0]
            App.openGame(pick.app_id)
        }
        step = 0
        later.start()
    }
    Timer { id: later; interval: 400; onTriggered: tour.place() }

    function place() {
        // The overlay sits in the window's root item, which holds everything else too.
        const root = parent ? parent.parent : null
        // No brief when the game doesn't need fixing: its status is the header's line instead.
        target = find(root, steps[step][0]) || (steps[step][0] === "brief" ? find(root, "headStatus") : null)
        const W = parent.width, H = parent.height
        if (target) {
            App.ui.scrollTo(target)
            const r = target.mapToItem(parent, 0, 0, target.width, target.height)
            let left = Math.min(Math.max(16, r.x), W - width - 16)
            let top = r.y + r.height + 12
            if (top + height > H - 16) top = Math.max(16, r.y - height - 12)
            if (r.width > W * 0.2 && r.height > H * 0.5) {
                left = Math.min(r.x + r.width + 16, W - width - 16)
                top = Math.max(16, r.y + 40)
            }
            x = left
            y = top
            outline.x = r.x - 4
            outline.y = r.y - 4
            outline.width = r.width + 8
            outline.height = r.height + 8
        } else {
            x = (W - width) / 2
            y = (H - height) / 2
        }
        open()
        next.forceActiveFocus()
    }

    function move(by) {
        const n = step + by
        if (n >= steps.length) return finish()
        step = Math.max(0, n)
        place()
    }

    function finish() {
        step = -1
        target = null
        close()
        if (!App.settings.tour_seen) App.setAppSetting("tour_seen", true)
    }
    onClosed: if (step >= 0) finish()

    // The outline around what this step is about.
    Rectangle {
        id: outline
        // In the overlay only while the tour runs: anything left in there, even hidden, keeps the
        // overlay above the window, where it took clicks meant for buttons with a hint.
        parent: tour.active ? tour.parent : null
        visible: tour.active && !!tour.target
        z: 999
        color: "transparent"
        radius: Kirigami.Units.cornerRadius
        border.width: 3
        border.color: Colors.accent
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        QQC2.Label { text: tour.active ? "Step " + (tour.step + 1) + " of " + tour.steps.length : ""; color: Colors.muted }
        Kirigami.Heading { text: tour.active ? tour.steps[tour.step][1] : ""; level: 2 }
        Para { say: tour.active ? tour.steps[tour.step][2] : "" }
        RowLayout {
            Layout.fillWidth: true
            NavLink { text: "Skip the tour"; run: () => tour.finish() }
            Item { Layout.fillWidth: true }
            CButton { visible: tour.step > 0; text: "Back"; run: () => tour.move(-1) }
            CButton { id: next; kind: "primary"; text: tour.step === tour.steps.length - 1 ? "Done" : "Next"; run: () => tour.move(1) }
        }
    }
}
