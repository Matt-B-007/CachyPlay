// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Where the game is on the way to working: crashed, tried a fix, testing, works with a fix.
RowLayout {
    id: track
    property var d: null
    property var ins: null
    readonly property var p: ins ? ins.progress : null
    readonly property bool shown: !!p && ["not_working", "testing", "seems_to_work", "works_with_fix"].indexOf(p.stage) >= 0
    readonly property int at: p ? ({ not_working: 1, testing: 2, seems_to_work: 2, works_with_fix: 3 })[p.stage] || 0 : 0
    readonly property var steps: {
        void App.rev
        if (!shown) return []
        const runs = Facts.runsOf(ins)
        const firstBad = runs.slice().reverse().find(r => r.outcome === "crash" || r.outcome === "problem")
        const fix = p.fix_label
        return [
            // After a driver update broke a game that worked: say so in the first step.
            p.broke_after ? ["Crashed again", "After the driver update on " + p.broke_after]
                : [at > 0 ? (firstBad && firstBad.outcome === "problem" ? "Had a problem" : "Crashed") : "Crashing",
                   firstBad ? Words.capitalise(Words.shortDay(firstBad.start)) + ", " + firstBad.text.replace(/^(graphics )?crash(ed)? /i, "") : "Found by CachyPlay"],
            [at > 1 ? "Tried a fix" : "Try a fix", at > 1 && fix ? Words.changesText(fix) : "You are here: pick the next one"],
            [at > 2 ? "Tested" : "Testing", at > 2 ? Words.plural(p.clean_runs, "clean run") : "Clean runs of " + Words.duration(p.needed_secs)],
            ["Works with a fix", at > 2 ? "Done. Nothing to do." : "After 3 of them"]
        ]
    }
    visible: shown
    spacing: Kirigami.Units.smallSpacing
    Accessible.name: "Progress"
    Repeater {
        model: App.keep(parent, "TrackView.qml:36", track.steps)
        RowLayout {
            required property var modelData
            required property int index
            readonly property bool done: index < track.at || (track.at === 3 && index === 3)
            readonly property bool now: index === track.at
            // The crash is behind it, but it's no success: red, grey once the game works.
            readonly property bool crash: index === 0 && done
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            spacing: Kirigami.Units.largeSpacing
            Rectangle {
                implicitWidth: Kirigami.Units.gridUnit * 1.5
                implicitHeight: implicitWidth
                Layout.alignment: Qt.AlignTop
                radius: width / 2
                color: parent.crash ? (track.at === 3 ? Colors.hover : Colors.bad) : parent.done ? Colors.good : parent.now ? Colors.accent : Colors.hover
                QQC2.Label {
                    anchors.centerIn: parent
                    text: parent.parent.crash ? "!" : parent.parent.done ? "✓" : String(parent.parent.index + 1)
                    color: parent.parent.crash ? (track.at === 3 ? Colors.muted : Colors.onDanger)
                         : parent.parent.done || parent.parent.now ? Colors.accentInk : Colors.muted
                    font.weight: Font.Bold
                }
            }
            ColumnLayout {
                spacing: 0
                Layout.fillWidth: true
                Para { say: modelData[0]; strong: true; color: parent.parent.now ? Colors.accent : Colors.text }
                Para { say: modelData[1]; muted: true; small: true }
            }
        }
    }
}
