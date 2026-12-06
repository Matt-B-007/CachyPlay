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
        columns: width > Kirigami.Units.gridUnit * 40 ? 2 : 1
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
                    const ins = App.insightsFor(g.app_id)
                    const sum = ins && ins.summary
                    const p = ins && ins.progress
                    const playing = App.livePlaying(g.app_id)
                    if (playing >= 0 && p && ["testing", "seems_to_work", "not_working"].indexOf(p.stage) >= 0)
                        return "Playing now: " + Words.duration(Math.min(playing, p.needed_secs)) + " of " + Words.duration(p.needed_secs) + " for a clean run."
                    return sum ? (sum.todo || sum.what) : "Working out the next step…"
                }
                RowLayout {
                    spacing: Kirigami.Units.largeSpacing
                    Layout.fillWidth: true
                    CoverArt {
                        Layout.preferredWidth: Kirigami.Units.gridUnit * 3.5
                        Layout.preferredHeight: Kirigami.Units.gridUnit * 5.2
                        Layout.alignment: Qt.AlignTop
                        appId: needs.g.app_id
                        name: needs.g.name
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Kirigami.Units.smallSpacing
                        Para { say: needs.g.name; strong: true }
                        StatusLine { light: needs.g.light; text: Words.statusText(needs.g); Layout.fillWidth: true }
                        Para { muted: true; say: "Next: " + needs.next }
                        CButton { text: "Open"; run: () => App.openGame(needs.g.app_id) }
                    }
                }
            }
        }
    }
    Para { visible: section.list.length > 4; muted: true; say: "And " + (section.list.length - 4) + " more in the game list." }
}
