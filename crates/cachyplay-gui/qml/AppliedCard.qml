// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Everything CachyPlay applies to this game right now, each with Undo.
Card {
    id: card
    property var d: null
    property var ins: null
    readonly property var items: ins ? ins.applied || [] : []
    visible: items.length > 0
    title: "Applied for this game"
    Para {
        muted: true
        say: card.d.summary.enabled ? "Everything CachyPlay adds when this game starts. Steam's launch options don't show these."
                                    : "CachyPlay is off for this game, so these aren't used right now (except a Proton switch, which is set in Steam)."
    }
    Repeater {
        model: App.keep(parent, "AppliedCard.qml:22", card.items)
        RowLayout {
            required property var modelData
            readonly property var it: modelData
            // The exact setting, and anything worth knowing about it.
            readonly property var row: (card.d.changes || []).find(c => c.status === "your_fix" && c.setting === it.label) || null
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing
            Pill { text: Words.appliedKind[it.kind] || "Fix"; among: card.items.map(x => Words.appliedKind[x.kind] || "Fix"); Layout.alignment: Qt.AlignTop }
            ColumnLayout {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                spacing: 0
                Para {
                    say: it.label.replace(/^Your settings: /, "") + (it.since ? " · since " + it.since.replace(/^(Today|Yesterday)/, w => w.toLowerCase()) : "") + (it.temporary ? " · for one start" : "")
                }
                Para { visible: !!row && !!row.why; muted: true; say: row ? row.why : "" }
                WhyNote { visible: !!row && !!row.technical; summary: "Show the technical setting"; body: row ? row.technical || "" : "" }
                Para { visible: !!it.worse; color: Colors.warn; say: it.worse ? "This made things worse for this game: " + it.worse + " Undo it." : "" }
            }
            CButton { kind: it.worse ? "primary" : ""; text: "Undo"; run: () => App.undoChange(card.d.summary.app_id, it) }
        }
    }
    NavLink { visible: card.items.length > 1; text: "Undo all"; run: () => App.undoAll(card.d.summary.app_id, card.items) }
}
