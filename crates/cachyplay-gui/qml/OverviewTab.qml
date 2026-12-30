// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The Overview tab: one card with what happened, the last starts and the next step. Around it only
// what needs the player: a question about the last start, and a fix worth having before anything
// goes wrong. Performance is on Setup, the first Proton and keeping a fix on Fixes, what changed on
// History; the card links to each.
ColumnLayout {
    id: tab
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property string appId: s.app_id
    readonly property var list: ins ? ins.suggestions || [] : []
    readonly property var p: ins ? ins.progress : null
    readonly property bool working: { void App.rev; return Facts.isWorking(appId) }
    spacing: Kirigami.Units.gridUnit

    // How the last start ended, when only the player can tell. Asked in a small window when the
    // game closed; put off or missed, it waits here.
    Card {
        id: askCard
        readonly property var ask: tab.p ? tab.p.ask : null
        visible: !!ask
        edge: Colors.accent
        RowLayout {
            Layout.fillWidth: true
            spacing: Kirigami.Units.largeSpacing
            Para {
                strong: true
                say: !askCard.ask ? "" : askCard.ask.long ? "It ran " + Words.duration(askCard.ask.secs) + " (" + askCard.ask.when.replace(/^(Today|Yesterday)/, w => w.toLowerCase()) + "). How did it end?"
                    : "It closed after " + Words.duration(askCard.ask.secs) + " (" + askCard.ask.when.replace(/^(Today|Yesterday)/, w => w.toLowerCase()) + "). What happened?"
            }
            CButton { objectName: "answerEnd"; text: "Answer"; run: () => App.ui.openEnd(Object.assign({ app_id: tab.appId, name: tab.s.name }, askCard.ask)) }
        }
    }

    MainCard { id: main; d: tab.d; ins: tab.ins }

    // "Did it help?" for each fix applied since the last start.
    Repeater {
        model: App.keep(parent, "OverviewTab.qml:35", tab.working ? [] : tab.list.filter(x => x.ask_verdict))
        Card {
            required property var modelData
            title: "Did \"" + modelData.title + "\" help?"
            Para { muted: true; say: "You've played " + tab.s.name + " since you applied it." }
            Flow {
                Layout.fillWidth: true
                Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                spacing: Kirigami.Units.smallSpacing
                CButton { text: "Yes, it works now"; run: () => App.setVerdict(tab.appId, modelData.id, true) }
                CButton { text: "No, still broken"; run: () => App.setVerdict(tab.appId, modelData.id, false) }
            }
        }
    }

    // Heads-up fixes CachyPlay offers before anything goes wrong.
    Repeater {
        model: App.keep(parent, "OverviewTab.qml:52", tab.list.filter(x => x.heads_up && x.status === "new"))
        Card {
            required property var modelData
            lead: true
            title: modelData.title
            Repeater { model: App.keep(parent, "OverviewTab.qml:57", modelData.why); Para { required property var modelData; muted: true; say: modelData } }
            Para { visible: !tab.s.enabled; say: "The CachyPlay switch for this game must be on for it to be used." }
            RowLayout {
                CButton { kind: main.fixable ? "" : "primary"; text: "Turn on Direct3D 12"; enabled: !App.busy; run: () => App.applyFix(tab.appId, modelData.id) }
                Para { muted: true; small: true; say: "You can undo it on the Fixes tab." }
            }
        }
    }
}
