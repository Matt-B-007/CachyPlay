// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import CachyPlay

// The words CachyPlay uses, worked out the same way everywhere: a game's status, times and
// durations, and the fixed labels. No layout here.
QtObject {
    id: words

    readonly property var badgeText: ({
        ready: "Ready", fix_available: "Fix available", your_tweaks: "Your tweaks",
        last_failed: "Last start failed", crashed: "Crashed recently", off: "Not using CachyPlay"
    })
    readonly property var lightText: ({ green: "Runs fine", yellow: "Trying a fix", red: "Not working", grey: "Not sure yet" })
    // One set of words for where a game stands, the same in the list, on the chip and on the track.
    readonly property var stageLabelText: ({
        not_working: "Not working", testing: "Testing a fix", seems_to_work: "Testing a fix",
        works_with_fix: "Works with a fix", runs_fine: "Runs fine"
    })
    readonly property var stageLightOf: ({
        not_working: "red", testing: "yellow", seems_to_work: "yellow", works_with_fix: "green", runs_fine: "green"
    })
    readonly property var confidence: ({ likely: "Likely", possible: "Possible", unsure: "Long shot" })
    readonly property var fixStatus: ({
        "new": ["Suggested", ""],
        applied: ["Applied", "Start the game to try it."],
        worked: ["Worked", "The game has run normally since you applied this."],
        didnt_help: ["Ruled out", "The game crashed again with this. Try the next suggestion, or undo it."]
    })
    readonly property var cause: ({
        heat: "The GPU slowed down", shaders: "Shaders being built", memory: "Memory ran out",
        timer: "Something on a timer", unknown: "No clear cause"
    })
    readonly property var levelText: ({ ok: "OK", warn: "Worth fixing", bad: "Problem", info: "Good to know" })
    // How a start ended: the same words wherever it's asked or shown.
    readonly property var noteChoices: [["fine", "It ran fine"], ["quit", "I closed it myself"], ["froze", "The picture froze, sound kept going"], ["black_screen", "The screen stayed black"],
        ["crash", "It crashed"], ["stutter", "It stuttered"], ["glitches", "The graphics glitched"], ["network", "Network lag"]]
    function noteText(kind) { return (noteChoices.find(x => x[0] === kind) || [kind, kind])[1] }
    readonly property var channelName: ({ stable: "Stable", beta: "Beta" })
    readonly property var appliedKind: ({ fix: "Fix", settings: "Your settings", proton: "Proton", shader_cache: "Shader cache" })
    // "Didn't help" first: a game that crashes as it did before wasn't made worse by the change.
    readonly property var undoReasons: [["didnt_help", "It didn't help"], ["worse", "It made things worse", "danger"], ["testing", "Just testing"]]

    /* "Moon Sweepers's fix" reads better as "Moon Sweepers' fix" (names ending in s). */
    function possessives(text) {
        text = String(text === undefined || text === null ? "" : text)
        return text.indexOf("s's") >= 0 ? text.replace(/\b([A-Z0-9][\w-]*s)'s(?![\w])/g, "$1'") : text
    }

    function times(n) { return n === 1 ? "once" : n + " times" }
    function plural(n, one, many) { return n + " " + (n === 1 ? one : (many || one + "s")) }
    function capitalise(text) { return text ? text[0].toUpperCase() + text.slice(1) : text }
    function initials(name) { return String(name || "").slice(0, 2).toUpperCase() }

    /* Where the player starts the game: "Steam", "Heroic" or "Lutris". */
    function launcherName(appId) {
        return /^heroic-/.test(appId || "") ? "Heroic" : /^lutris-/.test(appId || "") ? "Lutris" : "Steam"
    }
    /* Heroic and Lutris games say so next to their name; Steam games don't need to. */
    function storeTag(appId) {
        const m = /^(heroic|lutris)-/.exec(appId || "")
        return m ? (m[1] === "heroic" ? "Heroic" : "Lutris") : ""
    }

    function sameDay(a, b) {
        return a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate()
    }
    function parse(iso) {
        if (!iso) return null
        const t = new Date(typeof iso === "string" ? iso.replace(" ", "T") : iso)
        return isNaN(t.getTime()) ? null : t
    }

    /* "today", "yesterday", "Mar 3", or "Mar 3, 2024" for another year. */
    function playedDay(unix) {
        const d = new Date(unix * 1000)
        const now = new Date()
        const day = x => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime()
        const ago = Math.round((day(now) - day(d)) / 86400000)
        if (ago === 0) return "today"
        if (ago === 1) return "yesterday"
        return Qt.formatDate(d, d.getFullYear() === now.getFullYear() ? "MMM d" : "MMM d, yyyy")
    }

    function shortDay(iso) {
        const t = parse(iso)
        if (!t) return iso || ""
        const today = new Date()
        const y = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1)
        if (sameDay(t, today)) return "today"
        if (sameDay(t, y)) return "yesterday"
        return Qt.formatDate(t, "MMM d")
    }

    function monthDay(iso) {
        const t = parse(iso)
        return t ? Qt.formatDate(t, "MMM d") : iso || ""
    }

    /* A time for people to read, the way the core writes it: "Today, 9:37 PM", "Yesterday, …",
       then "Nov 27, 9:37 PM". 12- or 24-hour follows the system (app_info). */
    function when(iso) {
        const t = parse(iso)
        if (!t) return iso || ""
        const time = Qt.formatTime(t, App.hour12 ? "h:mm AP" : "HH:mm")
        const today = new Date()
        const yesterday = new Date(today.getFullYear(), today.getMonth(), today.getDate() - 1)
        const day = sameDay(t, today) ? "Today" : sameDay(t, yesterday) ? "Yesterday" : Qt.formatDate(t, "MMM d")
        return day + ", " + time
    }

    function dateTime(iso) {
        const t = parse(iso)
        return t ? Qt.formatDateTime(t, App.hour12 ? "MMM d, yyyy h:mm AP" : "MMM d, yyyy HH:mm") : iso || ""
    }

    /* "2 h 23 min", "2 h", "4 min", "55 s": as the core writes it (history::duration_text). */
    function duration(secs) {
        const s = Math.max(0, Math.floor(secs))
        if (s < 90) return s + " s"
        if (s < 3570) return Math.floor((s + 30) / 60) + " min"
        const m = Math.max(60, Math.floor(s / 60))
        return Math.floor(m / 60) + " h" + (m % 60 ? " " + m % 60 + " min" : "")
    }

    /* The label for a version that isn't a finished one. */
    function versionKind(tag) { return /-rc\b/.test(tag || "") ? "Release candidate" : "Beta" }

    function statusText(g) {
        if (g.waiting) return "Waiting for Steam to close"
        // Working games say when they last ran: "Runs fine · Mar 3".
        if (g.stage === "Runs fine" && g.last_played) return "Runs fine · " + playedDay(g.last_played)
        if (g.stage && g.stage !== "Not working") return g.stage
        if (g.light === "yellow") return "Trying a fix"
        if (g.gpu_crashes > 0) return "Crashed " + times(g.gpu_crashes)
        if (g.light === "red") return "Not working"
        if (g.light === "green" || g.light === "yellow") return lightText[g.light]
        if (g.played) return g.last_played ? "Not sure yet · " + playedDay(g.last_played) : "Not sure yet"
        if (g.badge === "fix_available" || g.badge === "your_tweaks") return badgeText[g.badge]
        return "Not played yet"
    }

    function updateWords(u) {
        if (!u) return "Checking for updates…"
        if (u.error) return "Couldn't check for updates"
        if (u.available && u.latest) return "Update ready: " + u.latest.tag
        if (u.no_releases) return "No release published yet"
        if (u.skipped && u.latest) return "You skipped " + u.latest.tag
        return u.last_checked ? "Up to date" : "Not checked yet"
    }

    /* What went in, for the track: "Direct3D 12 and GE-Proton11-12 (2 changes)". */
    function changesText(fix) {
        const together = fix.match(/^\d+ changes at once \((.*)\)$/)
        const parts = together ? together[1].split(", ") : / or /.test(fix) ? fix.split(/, | or /) : null
        if (!parts || parts.length < 2) return fix
        const bits = parts.map(x => x.replace(/^(Start in|Switch to|Turn on) /, ""))
        return bits.slice(0, -1).join(", ") + " and " + bits[bits.length - 1] + " (" + bits.length + " changes)"
    }

    /* Why the start going on now won't count as a clean run. */
    function notCountingText(s) {
        return s.enabled
            ? "This run won't count: it started without the fix. Quit and start it again from Steam"
            : "This run won't count: the fix isn't in use (turn CachyPlay on, or add it in Steam)"
    }

    function recentDetail(r) {
        if (r.running) return "Playing now"
        if (r.note && r.note.kind) {
            return ({ fine: "You said it ran fine", stutter: "You said it stuttered", glitches: "You said the graphics glitched",
                      crash: "You said it crashed", froze: "You said the picture froze", black_screen: "You said the screen stayed black",
                      network: "You said it was network lag", quit: "You closed it yourself" })[r.note.kind] || ""
        }
        return [r.tool, r.graphics].filter(Boolean).join(", ")
    }

    /* Release notes are markdown: headings, bullets and paragraphs, as a list of blocks. */
    function notesBlocks(md) {
        const out = []
        for (const raw of String(md || "").split(/\r?\n/)) {
            const line = raw.trim()
            const bullet = line.match(/^[-*]\s+(.*)/)
            if (bullet) { out.push({ kind: "bullet", text: bullet[1].replace(/\*\*/g, "") }); continue }
            if (!line) continue
            const head = line.match(/^#{1,6}\s+(.*)/)
            out.push(head ? { kind: "head", text: head[1] } : { kind: "para", text: line.replace(/\*\*/g, "") })
        }
        return out
    }

    /* `-dx12` in notes shows as code. Plain text in, rich text out (everything else escaped). */
    function codeRich(text) {
        const esc = s => String(s).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;")
        return String(text || "").split(/`([^`]+)`/).map((part, i) => i % 2 ? "<code>" + esc(part) + "</code>" : esc(possessives(part))).join("")
    }
}
