// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Needs you / Testing a fix on the Library: up to four games, each with its next step.
ColumnLayout {
    id: section
    property string title: ""
    property color tint: Colors.text
    property var list: []
    visible: list.length > 0
    spacing: Kirigami.Units.largeSpacing
    Layout.fillWidth: true
    Kirigami.Heading { text: section.title; level: 2; color: section.tint }
    GridLayout {
        Layout.fillWidth: true
        columns: (parent ? parent.width : width) > Kirigami.Units.gridUnit * 40 ? 2 : 1
        columnSpacing: Kirigami.Units.largeSpacing
        rowSpacing: Kirigami.Units.largeSpacing
        Repeater {
            model: App.keep(parent, "NeedsSection.qml:24", section.list.slice(0, 4))
            Card {
                id: needs
                required property var modelData
                readonly property var g: modelData
                Component.onCompleted: App.wantInsights(g.app_id)
                readonly property string next: {
                    void App.rev
                    const ins = Facts.insightsFor(g.app_id)
                    const sum = ins && ins.summary
                    const p = ins && ins.progress
                    const playing = Facts.livePlaying(g.app_id)
                    if (playing >= 0 && p && ["testing", "seems_to_work", "not_working"].indexOf(p.stage) >= 0)
                        return "Playing now: " + Words.duration(Math.min(playing, p.needed_secs)) + " of " + Words.duration(p.needed_secs) + " for a clean run."
                    return sum ? (sum.todo || sum.what) : "Working out the next step…"
                }
                // Cover on the left, words beside it. Plain positioning, not a row layout: the
                // words wrap to the space beside the cover and the card grows with them (a row
                // layout in a card in a grid went round in circles over the wrapping).
                Item {
                    id: body
                    Layout.fillWidth: true
                    implicitHeight: Math.max(cover.height, words.implicitHeight)
                    CoverArt {
                        id: cover
                        width: Kirigami.Units.gridUnit * 3.5
                        height: Kirigami.Units.gridUnit * 5.2
                        appId: needs.g.app_id
                        name: needs.g.name
                    }
                    Column {
                        id: words
                        x: cover.width + Kirigami.Units.largeSpacing
                        width: body.width - x
                        spacing: Kirigami.Units.smallSpacing
                        Para { say: needs.g.name; strong: true; width: words.width }
                        StatusLine { light: needs.g.light; text: Words.statusText(needs.g); width: words.width }
                        Para { muted: true; say: "Next: " + needs.next; width: words.width }
                        CButton { text: "Open"; run: () => App.openGame(needs.g.app_id) }
                    }
                }
            }
        }
    }
    Para { visible: section.list.length > 4; muted: true; say: "And " + (section.list.length - 4) + " more in the game list." }
}
