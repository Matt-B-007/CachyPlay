// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The brief: what happened, why, what to do, and one main button. For a game that works with a
// fix, the middle and right say where the fix lives and offer to keep it in Steam.
Card {
    id: brief
    objectName: "brief"
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property var sum: ins ? ins.summary : null
    readonly property var p: ins ? ins.progress : null
    readonly property bool works: !!p && p.stage === "works_with_fix"
    readonly property var home: ins ? Facts.fixHome(d, ins) : null
    readonly property bool showHome: !!home && (works || home.can_undo || (home.in_steam && !s.enabled && !!p && !!p.fix_label))
    // Nothing has gone wrong: no cause to explain and nothing to fix.
    readonly property bool calm: !!sum && ["grey", "green"].indexOf(sum.light) >= 0 && !(p && ["not_working", "testing", "seems_to_work"].indexOf(p.stage) >= 0)
    readonly property bool testing: Facts.testingStage(p)
    readonly property int playing: { void App.rev; return Facts.livePlaying(s.app_id) }
    lead: true

    Para {
        visible: !!brief.s.removed_in_steam && !brief.s.waiting
        say: "CachyPlay was removed from this game's launch options in Steam. Editing launch options in Steam replaces the whole line, including CachyPlay's part. Turn the CachyPlay switch back on to put it back; your new options are kept. Tip: use \"Try these settings\" on the Setup tab (under Advanced) instead, so Steam's launch options never change."
    }

    GridLayout {
        visible: !!brief.sum
        Layout.fillWidth: true
        columns: width > Kirigami.Units.gridUnit * 40 ? 3 : 1
        columnSpacing: Kirigami.Units.gridUnit
        rowSpacing: Kirigami.Units.gridUnit

        ColumnLayout {
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            QQC2.Label { text: "What happened"; color: Colors.muted; font.weight: Font.DemiBold }
            Para { say: brief.sum ? brief.sum.what : "" }
        }

        FixHomeBlock { visible: brief.showHome; d: brief.d; home: brief.home || ({}); Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 1 }
        KeepBlock { visible: brief.showHome; d: brief.d; home: brief.home || ({}); Layout.alignment: Qt.AlignTop; Layout.preferredWidth: 1 }

        ColumnLayout {
            visible: !brief.showHome && !!brief.sum && !!brief.sum.why && !brief.calm
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            QQC2.Label { text: brief.testing ? "How it's tested" : "Why"; color: Colors.muted; font.weight: Font.DemiBold }
            Para { say: brief.sum && brief.sum.why ? brief.sum.why : "" }
        }

        ColumnLayout {
            visible: !brief.showHome
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            QQC2.Label { text: "What to do"; color: Colors.muted; font.weight: Font.DemiBold }
            Para {
                say: !brief.sum ? "" : brief.testing && brief.playing >= 0
                    ? (!brief.p.playing_counts ? Words.notCountingText(brief.s)
                       : brief.playing >= brief.p.needed_secs ? "It has run long enough without a crash: quit whenever you like and it counts as a clean run."
                       : "Keep playing. Once it has run " + Words.duration(brief.p.needed_secs) + " without a crash and you quit, it counts as a clean run.")
                    : (!brief.calm && brief.sum.todo) || (brief.s.enabled ? "Nothing right now. CachyPlay checks every start." : "Nothing right now.")
            }
            Flow {
                Layout.fillWidth: true
                Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                spacing: Kirigami.Units.smallSpacing
                CButton {
                    visible: !!brief.sum && !!brief.sum.fix_id && !brief.calm
                    kind: "primary"
                    text: App.busy ? "Fixing…" : "Fix it"
                    enabled: !App.busy
                    run: () => App.fixIt(brief.s.app_id)
                }
                CButton { text: "Everything to try"; tip: "All suggestions, most likely first, and what's ruled out"; run: () => { App.tab = "fixes"; App.touch() } }
                CButton { text: "Report a problem"; tip: "Save a bug report for this game"; run: () => App.ui.openReport({ appId: brief.s.app_id }) }
            }
            Para {
                visible: !!brief.sum && !!brief.sum.fix_id && !brief.calm
                muted: true
                small: true
                say: brief.sum && brief.sum.fix_label ? "Fix it tries: " + brief.sum.fix_label + ". You can undo it." : ""
            }
        }
    }
}
