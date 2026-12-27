// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Ruled out: what has been tried and didn't help.
Card {
    id: card
    property var ins: null
    readonly property var names: {
        if (!ins) return []
        const all = ((ins.find_cause && ins.find_cause.ruled_out) || []).concat((ins.suggestions || []).filter(x => x.status === "didnt_help").map(x => x.title))
        const seen = {}
        return all.filter(n => { const k = n.toLowerCase(); if (seen[k]) return false; seen[k] = true; return true })
    }
    visible: names.length > 0
    title: "Ruled out (" + names.length + ")"
    Flow {
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.smallSpacing
        Repeater { model: App.keep(parent, "RuledOutCard.qml:23", card.names); Pill { required property var modelData; text: modelData } }
    }
    Para { muted: true; small: true; say: "Tried, and it crashed anyway. Each one can be tried again from its suggestion above." }
}
