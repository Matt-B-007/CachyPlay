// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2

// A controller moves around the whole window. The D-pad or left stick moves to the nearest
// control in that direction, A presses it, B goes back or closes what's open. Inside a dialog it
// stays there. (Held directions repeat; that's done where the buttons are read.)
//
//   A: press        B: back / close        X: Library        Y: report a problem
//   LB / RB: previous / next game          LT / RT: previous / next tab on a game
//   Start: Settings                        Back / Select: Notices
QtObject {
    id: pad

    /* The open popup (dialog, menu, Notices), else the whole window. */
    function scope(win) {
        const top = win.topPopup()
        return top ? top.contentItem : win.contentItem.parent
    }

    function inside(item, root) {
        for (let p = item; p; p = p.parent) if (p === root) return true
        return false
    }

    function shown(item) {
        for (let p = item; p; p = p.parent) if (!p.visible || p.opacity === 0) return false
        return item.width > 0 && item.height > 0
    }

    /* Every control focus can go to inside the scope. */
    function targets(win, root) {
        const out = []
        let start = win.contentItem
        let it = start.nextItemInFocusChain(true)
        for (let i = 0; it && i < 3000; i++) {
            if (out.indexOf(it) >= 0) break
            if (it.enabled && shown(it) && inside(it, root)) out.push(it)
            it = it.nextItemInFocusChain(true)
        }
        return out
    }

    /* The nearest control in a direction: mostly along it, a little to the side. */
    function nearestIn(dir, from, list, win) {
        const a = from.mapToItem(null, 0, 0, from.width, from.height)
        const ax = a.x + a.width / 2, ay = a.y + a.height / 2
        let best = null, bestScore = Infinity
        for (const el of list) {
            if (el === from) continue
            const b = el.mapToItem(null, 0, 0, el.width, el.height)
            const dx = b.x + b.width / 2 - ax, dy = b.y + b.height / 2 - ay
            const gapX = Math.max(0, b.x - (a.x + a.width), a.x - (b.x + b.width))
            const gapY = Math.max(0, b.y - (a.y + a.height), a.y - (b.y + b.height))
            let along, side
            if (dir === "up") { along = -dy; side = gapX; if (b.y + b.height > a.y + 2) continue }
            else if (dir === "down") { along = dy; side = gapX; if (b.y < a.y + a.height - 2) continue }
            else if (dir === "left") { along = -dx; side = gapY; if (b.x + b.width > a.x + 2) continue }
            else { along = dx; side = gapY; if (b.x < a.x + a.width - 2) continue }
            if (along <= 0) continue
            const score = along + side * 2.5
            if (score < bestScore) { bestScore = score; best = el }
        }
        return best
    }

    function focus(item, win) {
        if (!item) return
        win.padMode = true
        item.forceActiveFocus(Qt.TabFocusReason)
        App.ui.scrollTo(item)
    }

    function move(dir, win) {
        const root = scope(win)
        const list = targets(win, root)
        if (!list.length) return
        const cur = win.activeFocusItem
        if (!cur || !inside(cur, root) || list.indexOf(cur) < 0) { focus(list[0], win); return }
        focus(nearestIn(dir, cur, list, win), win)
    }

    function back(win) {
        const top = win.topPopup()
        if (top) { top.close(); return }
        if (win.settingsOpen || win.friendsOpen) { win.showGames(); return }
        if (App.selected) App.goHome()
    }

    function press(button, win) {
        win.padMode = true
        if (["up", "down", "left", "right"].indexOf(button) >= 0) return move(button, win)
        const el = win.activeFocusItem
        if (button === "a") {
            if (!el || el instanceof TextInput || el instanceof TextEdit) { if (!el) move("down", win); return }
            if (el.toggle && el.checkable) { el.toggle(); if (el.toggled) el.toggled() }
            if (el.clicked) el.clicked()
            return
        }
        if (button === "b") return back(win)
        if (win.topPopup()) return // the rest wait until the dialog is answered
        if (button === "x") { win.showGames(); App.goHome() }
        else if (button === "y") App.ui.openReport(App.selected ? { appId: App.selected } : {})
        else if (button === "start") { if (win.settingsOpen) win.settingsOpen = false; else App.ui.openSettings("") }
        else if (button === "back") App.ui.openNotices()
        else if (button === "lb" || button === "rb") {
            const ids = []
            for (const g of Facts.railGroups(Facts.games().filter(Facts.matches))) for (const x of g[2]) ids.push(x.app_id)
            if (!ids.length) return
            const i = ids.indexOf(App.selected)
            App.openGame(ids[i < 0 ? 0 : (i + (button === "rb" ? 1 : ids.length - 1)) % ids.length])
        } else if ((button === "lt" || button === "rt") && App.selected) {
            const tabs = ["overview", "fixes", "settings", "history"]
            const i = tabs.indexOf(App.tab)
            App.tab = tabs[(i + (button === "rt" ? 1 : 3)) % 4]
            App.touch()
        }
    }
}
