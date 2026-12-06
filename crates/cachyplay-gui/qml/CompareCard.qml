// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// This game next to games that run fine on the same PC.
Card {
    id: card
    property var ins: null
    readonly property var rows: ins && ins.this_setup ? [ins.this_setup].concat((ins.working || []).slice(0, 3)) : []
    title: "Compared with games that run fine"
    Para { muted: true; say: "Same PC, same driver. Differences are worth trying one at a time." }
    GridLayout {
        Layout.fillWidth: true
        columns: card.rows.length + 1
        columnSpacing: Kirigami.Units.largeSpacing
        rowSpacing: Kirigami.Units.smallSpacing
        QQC2.Label { text: "" }
        Repeater { model: App.keep(parent, "CompareCard.qml:21", card.rows); Para { required property var modelData; required property int index; say: modelData.name; strong: true; color: index === 0 ? Colors.accent : Colors.text } }
        QQC2.Label { text: "Status"; color: Colors.muted }
        Repeater { model: App.keep(parent, "CompareCard.qml:23", card.rows); Para { required property var modelData; required property int index; say: index === 0 ? "Not working" : "Ran " + Words.duration(modelData.minutes * 60); color: index === 0 ? Colors.bad : Colors.good } }
        QQC2.Label { text: "Proton"; color: Colors.muted }
        Repeater { model: App.keep(parent, "CompareCard.qml:25", card.rows); Para { required property var modelData; say: modelData.tool || "Native Linux" } }
        QQC2.Label { text: "Graphics"; color: Colors.muted; visible: !!card.ins && !!card.ins.this_graphics }
        Repeater { model: App.keep(parent, "CompareCard.qml:27", card.ins && card.ins.this_graphics ? card.rows : []); Para { required property var modelData; required property int index; say: index === 0 ? card.ins.this_graphics : "—"; muted: index > 0 } }
        QQC2.Label { text: "Launch options"; color: Colors.muted }
        Repeater { model: App.keep(parent, "CompareCard.qml:29", card.rows); CodeText { required property var modelData; text: modelData.launch_options && modelData.launch_options.trim() ? modelData.launch_options.trim() : "None" } }
    }
}
