// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import CachyPlay

// The app-wide notices at the top of the window, and dismissing them.
QtObject {
    /* ---------- notices ---------- */
    /* App-wide notices: behind the Notices button on every page, and in full on Library. Each is
       { id, key, kind: info|warn|bad, title, text, actions: [{label, run, primary}], noticeOnly,
       dismiss }. Dismissed ones stay hidden until what they're about changes (the key). */
    function banners() {
        void App.rev
        const o = App.overview
        if (!o) return []
        const out = []
        const add = (b) => { b.dismiss = b.dismiss !== false; out.push(b) }
        if (!o.installed_cli) {
            add({ id: "install", key: "1", kind: "info", title: "Install CachyPlay before turning games on",
                  text: "Steam needs to find CachyPlay in a fixed place, not in your Downloads folder.",
                  actions: [{ label: "Install", primary: true, run: App.installSelf }] })
        }
        if (!o.steam) {
            add({ id: "no-steam", key: o.steam_error || "", kind: "bad", title: "Steam wasn't found",
                  text: o.steam_error || "Install Steam and log in once.", actions: [] })
        } else if (o.steam.blocked_reason) {
            const waiting = (App.live && App.live.waiting) || []
            if (o.steam.kind === "flatpak" || !o.steam.running) {
                add({ id: "steam-blocked", key: o.steam.blocked_reason, kind: o.steam.kind === "flatpak" ? "bad" : "warn",
                      title: o.steam.kind === "flatpak" ? "Flatpak Steam" : "Read-only for now", text: o.steam.blocked_reason, actions: [] })
            } else if (waiting.length && o.steam.can_queue) {
                add({ id: "waiting", key: JSON.stringify(waiting), kind: "warn",
                      title: (waiting.length === 1 ? "1 change is" : waiting.length + " changes are") + " waiting for Steam to close.",
                      text: "", tip: o.steam.blocked_reason,
                      actions: [{ label: "Apply now (restarts Steam)", primary: true, run: App.applyNow,
                                  tip: "Closes Steam, makes the changes, and opens Steam again" },
                                { label: "Close Steam for me", run: App.closeSteam }] })
            }
        }
        const problems = (App.pcCheck || []).filter(c => c.level === "bad")
        if (problems.length) {
            add({ id: "pc-check", key: problems.map(c => c.title).sort().join("|"), kind: "bad",
                  title: problems.length === 1 ? problems[0].title : "The PC check found " + problems.length + " problems",
                  text: problems.length === 1 ? problems[0].detail : problems.map(c => c.title).join(", ") + ".",
                  actions: [{ label: "See how to fix", run: function () { App.ui.openSettings("pc") } }] })
        }
        if (App.lastCrash) {
            add({ id: "", key: "", kind: "warn", dismiss: false, title: "CachyPlay closed unexpectedly last time",
                  text: App.lastCrash.details ? "A crash report was saved. Sending it helps fix the problem."
                                          : "It may have been closed by the system or a power cut. A bug report helps if it keeps happening.",
                  actions: [{ label: "Report", run: function () {
                                const c = App.lastCrash
                                dismissCrash()
                                App.ui.openReport({ problem: "CachyPlay closed unexpectedly." + (c && c.details ? "" : " (No crash trace: it may have been closed by the system.)") })
                            } },
                            { label: "Dismiss", run: dismissCrash }] })
        }
        // Games that work again don't count any more; with fewer than two left there's no pattern.
        const sc = o.system_crashes
        const fixed = {}
        for (const g of o.games) if (g.light === "green") fixed[g.name] = true
        const still = sc ? sc.programs.filter(n => !fixed[n]) : []
        if (sc && still.length >= 2) {
            add({ id: "driver-crashes", key: sc.crashes + ":" + still.join("|"), kind: "warn", noticeOnly: true,
                  title: still.length === sc.programs.length ? sc.crashes + " graphics driver crashes in " + still.length + " different games"
                                                             : "Graphics driver crashes in " + still.length + " different games",
                  text: still.join(", ") + ". When several games crash the same way, the cause is usually the driver or an add-on every game loads, not the games.",
                  actions: [] })
        }
        // A game set to a Proton that's gone: Steam can't start it with it.
        for (const m of o.missing_protons || []) {
            const mm = m
            add({ id: "missing:" + m.app_id, key: m.tool, kind: "warn", title: m.tool + " isn't installed any more",
                  text: m.game + " is set to it in Steam, so Steam can't start it with it." + (m.replacement ? " " + m.replacement.display + " is the closest one you have." : ""),
                  actions: [m.replacement
                      ? { label: Facts.canQueueNow() && !Facts.viaTool(m.app_id) ? "Switch to " + m.replacement.display + " when Steam closes" : "Switch to " + m.replacement.display,
                          run: function () { App.compatAction("switch_compat_tool", { app_id: mm.app_id, name: mm.replacement.name }) } }
                      : { label: "Open the game", run: function () { App.openGame(mm.app_id) } }] })
        }
        // A new GE-Proton: it doesn't update itself, and nobody opens ProtonUp-Qt every day.
        const ge = o.ge_news
        if (ge) {
            add({ id: "ge-proton", key: ge.latest, kind: "info", noticeOnly: true, title: ge.latest + " is out",
                  text: "You have " + ge.installed + ". Install it with ProtonUp-Qt (sudo pacman -S protonup-qt) and restart Steam. Games that work keep the Proton they're on.",
                  actions: [{ label: "What's new", run: function () { App.openUrl(ge.url) } }] })
        }
        const dismissed = o.dismissed || {}
        // What stops games first, what's merely waiting next, news last. (Sorting keeps the order
        // of equals.)
        const rank = b => b.id === "no-steam" ? 0 : b.id.startsWith("missing:") ? 1 : b.id === "driver-crashes" ? 2
                        : b.kind === "bad" ? 3 : b.kind === "warn" ? 4 : b.id === "install" ? 5 : 6
        out.sort((a, b) => rank(a) - rank(b))
        const shown = out.filter(b => !b.id || dismissed[b.id] !== b.key)
        App.hiddenNotices = out.length - shown.length
        return shown
    }

    function dismissNotice(id, key) {
        App.call("dismiss_notice", { id: id, key: key }).then(function () {
            const d = Object.assign({}, App.overview.dismissed || {})
            d[id] = key
            App.overview.dismissed = d
            App.touch()
        }, App.fail)
    }

    function showDismissedNotices() {
        return App.call("show_dismissed_notices").then(function () {
            App.overview.dismissed = {}
            App.touch()
        }, App.fail)
    }

    function dismissCrash() {
        App.lastCrash = null
        App.call("dismiss_crash").catch(function () {})
        App.touch()
    }
}
