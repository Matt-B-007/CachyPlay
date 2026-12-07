// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay

// For --check-window: on the page showing, look for things drawn on top of each other or spilling
// out of the row or column they're in, at three window widths (as it opens, its narrowest, wide). Each problem is printed as
// "layout problem: …" and makes the check fail, naming the page and the item.
Item {
    id: lc
    property var win: null
    property string page: ""
    property var problems: []
    property var widths: []
    property int widthAt: 0
    property var done: null
    readonly property int slack: 2 // pixels of rounding allowed

    // "Card", "QQuickColumnLayout", … from "Card_QMLTYPE_42(0x…)".
    function typeName(it) {
        return String(it).replace(/\(.*$/, "").replace(/_QML(TYPE)?_\d+.*$/, "")
    }
    function isLayout(it) {
        return /^QQuick(ColumnLayout|RowLayout|GridLayout|Flow|Row|Column)$/.test(typeName(it))
    }
    function isControl(it) {
        try { return it.background !== undefined && it.contentItem !== undefined } catch (e) { return false }
    }
    function shown(it) {
        return it && it.visible && it.opacity > 0.01 && it.width > 0.5 && it.height > 0.5
    }
    // Enough to find it: the words it shows, if any, and the types around it.
    // For a control: the width it asks for, and where that comes from (its style's frame or its
    // content), so a summary shows why something is too wide, not only that it is.
    function asks(it) {
        if (!isControl(it)) return ""
        try {
            return " [asks for " + Math.round(it.implicitWidth) + " px: style frame " + Math.round(it.implicitBackgroundWidth) +
                   ", content " + Math.round(it.implicitContentWidth) + "]"
        } catch (e) { return "" }
    }
    function describe(it) {
        let words = ""
        for (const p of ["text", "title", "say", "label"]) {
            try { if (typeof it[p] === "string" && it[p]) { words = it[p]; break } } catch (e) {}
        }
        const path = []
        for (let x = it, n = 0; x && n < 4; x = x.parent, n++) path.unshift(typeName(x))
        return path.join(" › ") + (words ? " \"" + words.slice(0, 50) + "\"" : "") + asks(it)
    }
    // The innermost piece that's wider than `limit` (what forces the spill).
    function widest(it, limit) {
        let found = null
        for (let i = 0; i < it.children.length; i++) {
            const k = it.children[i]
            // Stops at a control: the control (with what it asks for) says more than its frame.
            if (shown(k) && k.width > limit + slack) found = isControl(k) ? k : (widest(k, limit) || k)
        }
        return found
    }
    function note(what) {
        const line = "layout problem (" + lc.page + ", window " + Math.round(lc.win.width) + " px wide): " + what
        if (lc.problems.indexOf(line) < 0) {
            lc.problems.push(line)
            console.warn(line)
        }
    }
    // Text that doesn't wrap or shorten itself and is wider than its box is drawn over whatever
    // is next to it.
    function textSpills(it) {
        try {
            return typeof it.contentWidth === "number" && typeof it.elide === "number" && typeof it.wrapMode === "number"
                && it.elide === Text.ElideNone && it.wrapMode === Text.NoWrap && it.text !== ""
                && it.contentWidth > it.width + slack
        } catch (e) { return false }
    }
    // The box around a part's children that are actually shown (Qt's childrenRect also counts
    // hidden ones).
    function shownRect(it) {
        let r = null
        for (let i = 0; i < it.children.length; i++) {
            const c = it.children[i]
            if (!shown(c)) continue
            if (!r) r = { x: c.x, y: c.y, right: c.x + c.width, bottom: c.y + c.height }
            else {
                r.x = Math.min(r.x, c.x); r.y = Math.min(r.y, c.y)
                r.right = Math.max(r.right, c.x + c.width); r.bottom = Math.max(r.bottom, c.y + c.height)
            }
        }
        return r ? { x: r.x, y: r.y, width: r.right - r.x, height: r.bottom - r.y } : null
    }
    function scan(item) {
        if (!shown(item)) return
        if (textSpills(item))
            note(describe(item) + " is " + Math.round(item.contentWidth) + " px of text in a " + Math.round(item.width) + " px box, so it's drawn over what's next to it")
        const kids = []
        for (let i = 0; i < item.children.length; i++) if (shown(item.children[i])) kids.push(item.children[i])
        if (isLayout(item)) {
            for (const k of kids) {
                if (k.x < -slack || k.y < -slack || k.x + k.width > item.width + slack || k.y + k.height > item.height + slack)
                {
                    const w = k.width > item.width + slack ? widest(k, item.width) : null
                    note(describe(k) + " spills out of its " + typeName(item) + " (" + Math.round(k.x) + "," + Math.round(k.y) + " " +
                         Math.round(k.width) + "×" + Math.round(k.height) + " in " + Math.round(item.width) + "×" + Math.round(item.height) + ")" +
                         (w ? "; the widest part inside is " + describe(w) + ", " + Math.round(w.width) + " px" : ""))
                }
            }
            // A part's own contents taller or wider than the space the row or column gave it
            // are drawn over its neighbours (a wrapping key whose height wasn't updated, say).
            for (const k of kids) {
                // Controls (buttons, check boxes, fields, tab bars) are drawn by the style, which may
                // put frames and focus rings a little outside the control on purpose: their own
                // insides aren't judged, only where the control sits.
                if (k.clip || isControl(k) || /Flickable|ScrollView|ListView|GridView|Popup|Overlay/.test(typeName(k))) continue
                const r = shownRect(k)
                if (r && (r.y + r.height > k.height + slack || r.x + r.width > k.width + slack))
                    note(describe(k) + "'s contents (" + Math.round(r.width) + "×" + Math.round(r.height) + ") don't fit the " +
                         Math.round(k.width) + "×" + Math.round(k.height) + " it was given, so they're drawn over what's next to it")
            }
            for (let i = 0; i < kids.length; i++) {
                for (let j = i + 1; j < kids.length; j++) {
                    const a = kids[i], b = kids[j]
                    const w = Math.min(a.x + a.width, b.x + b.width) - Math.max(a.x, b.x)
                    const h = Math.min(a.y + a.height, b.y + b.height) - Math.max(a.y, b.y)
                    if (w > slack && h > slack) note(describe(a) + " overlaps " + describe(b))
                }
            }
        }
        // In a control, only its content is looked at (a scrolling page, a card's insides); its
        // background is the style's frame and focus ring, drawn a little outside on purpose.
        if (isControl(item)) {
            if (item.contentItem) scan(item.contentItem)
        } else {
            for (const k of kids) scan(k)
        }
    }
    function scanNow() {
        scan(lc.win.contentItem)
        if (lc.win.overlay) scan(lc.win.overlay)
    }

    // Check the page at each width, then put the width back and call `then`.
    function check(pageName, then) {
        lc.page = pageName
        lc.done = then
        // As it opens, as narrow as the window can be made (its minimum width, which grows with the
        // text size), and wide.
        lc.widths = [Math.round(lc.win.width), Math.ceil(lc.win.minimumWidth), Math.max(1900, Math.ceil(lc.win.minimumWidth) + 400)]
        lc.widthAt = 0
        settle.start()
    }
    Timer {
        id: settle
        interval: 400
        onTriggered: {
            lc.scanNow()
            lc.widthAt++
            if (lc.widthAt < lc.widths.length) {
                lc.win.width = lc.widths[lc.widthAt]
                settle.start()
            } else {
                lc.win.width = lc.widths[0]
                if (lc.done) lc.done()
            }
        }
    }
}
