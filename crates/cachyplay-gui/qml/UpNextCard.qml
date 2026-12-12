// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Up next: the next suggestions after the one "Fix it" tries.
Card {
    id: card
    property var d: null
    property var ins: null
    readonly property string appId: d.summary.app_id
    readonly property var list: ins ? ins.suggestions : null
    readonly property var sum: ins ? ins.summary : null
    readonly property var next: {
        void App.rev
        if (!list || Facts.isWorking(appId)) return []
        if (sum && ["grey", "green"].indexOf(sum.light) >= 0 && !(ins.progress && ["not_working", "testing", "seems_to_work"].indexOf(ins.progress.stage) >= 0)) return []
        return list.filter(x => x.status === "new" && x.id !== (sum && sum.fix_id)).slice(0, 3)
    }
    readonly property string blocked: { void App.rev; return Facts.editBlocked() }
    visible: next.length > 0
    title: "Up next"
    Repeater {
        model: App.keep(parent, "UpNextCard.qml:26", card.next)
        RowLayout {
            required property var modelData
            readonly property var sug: modelData
            Layout.fillWidth: true
            ColumnLayout {
                spacing: 0
                Layout.fillWidth: true
                Para { say: sug.title; strong: true }
                Para {
                    muted: true
                    small: true
                    say: [Words.confidence[sug.confidence], sug.big_step ? "big step, undoable" : sug.fix || sug.switch_tool ? "one click, undoable" : null].filter(Boolean).join(" · ")
                }
            }
            CButton {
                visible: !!sug.fix
                text: sug.try_again ? "Try again" : "Try"
                enabled: !App.busy
                run: () => sug.try_again ? App.tryAgain(card.appId, sug.id) : App.applyFix(card.appId, sug.id)
            }
            CButton {
                visible: !sug.fix && !!sug.switch_tool && !sug.switched
                text: "Try"
                enabled: !card.blocked || Facts.canQueueNow() || Facts.viaTool(card.appId)
                tip: Facts.viaTool(card.appId) ? "" : card.blocked
                run: () => App.compatAction("switch_compat_tool", { app_id: card.appId, name: sug.switch_tool.name })
            }
            NavLink { visible: !sug.fix && !(sug.switch_tool && !sug.switched); text: "How"; run: () => { App.tab = "fixes"; App.touch() } }
        }
    }
    NavLink {
        visible: !!card.list && card.list.filter(x => x.status === "new").length > card.next.length + (card.sum && card.sum.fix_id ? 1 : 0)
        text: "See every suggestion"
        run: () => { App.tab = "fixes"; App.touch() }
    }
}
