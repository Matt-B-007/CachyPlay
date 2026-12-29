// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// One suggested fix: why CachyPlay thinks so, what would prove it, the steps, and its button.
Card {
    id: card
    property string appId: ""
    property var ins: null
    property var sug: ({})
    property int number: 1
    // Another change is being tested: this one can still be applied (App asks first), but nothing
    // invites it.
    property bool waits: false
    readonly property string blocked: { void App.rev; return Facts.editBlocked() }
    readonly property bool queue: { void App.rev; return Facts.canQueueNow() }
    readonly property bool tool: Facts.viaTool(appId)
    readonly property var applied: ins && sug.fix ? (ins.applied || []).find(a => a.id === sug.fix.id) : null
    readonly property var cacheItem: ins ? (ins.applied || []).find(a => a.id === "shader_cache") : null
    edge: lead ? Colors.accent : sug.big_step ? Colors.warn : Colors.cardEdge

    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing
        QQC2.Label { text: String(card.number); color: Colors.muted; font.weight: Font.Bold }
        Kirigami.Heading { text: Words.possessives(card.sug.title); level: 3; wrapMode: Text.Wrap; Layout.fillWidth: true }
        Pill { visible: !!card.sug.big_step; text: "Big step"; tint: Colors.warn }
        Pill {
            visible: card.sug.status !== "new"
            text: (Words.fixStatus[card.sug.status] || [""])[0]
            strong: true
            tint: card.sug.status === "worked" ? Colors.good : card.sug.status === "didnt_help" ? Colors.muted : Colors.accent
        }
        Pill {
            text: Words.confidence[card.sug.confidence] || ""
            QQC2.ToolTip.text: "How sure CachyPlay is"
        }
    }
    Repeater { model: App.keep(parent, "SuggestionCard.qml:39", card.sug.why || []); Para { required property var modelData; say: "• " + modelData } }
    Para { visible: !!card.sug.proof; say: card.sug.proof ? "What would prove it: " + card.sug.proof : "" }
    // Only fixes CachyPlay applied have a "worked / didn't help" story to tell.
    Para {
        visible: card.sug.status !== "new" && (!!card.sug.fix || !!card.sug.switched)
        muted: true
        say: (Words.fixStatus[card.sug.status] || ["", ""])[1]
    }
    Repeater {
        model: App.keep(parent, "SuggestionCard.qml:48", card.sug.steps || [])
        Para { required property var modelData; required property int index; say: (index + 1) + ". " + modelData }
    }

    // A Proton switch.
    RowLayout {
        visible: !!card.sug.switch_tool
        CButton {
            visible: !!card.sug.switched
            text: card.queue ? "Undo when Steam closes" : "Undo"
            enabled: !card.blocked || card.queue
            tip: card.blocked
            run: () => App.compatAction("undo_compat_tool", { app_id: card.appId })
        }
        CButton {
            visible: !card.sug.switched && !!card.sug.switch_tool
            kind: card.waits ? "" : "primary"
            text: card.sug.switch_tool ? (card.queue && !card.tool ? "Switch to " + card.sug.switch_tool.display + " when Steam closes" : "Switch to " + card.sug.switch_tool.display) : ""
            enabled: !card.blocked || card.queue || card.tool
            tip: card.tool ? "" : card.blocked
            run: () => App.compatAction("switch_compat_tool", { app_id: card.appId, name: card.sug.switch_tool.name })
        }
        Para { visible: !!card.blocked && !card.queue; muted: true; say: "Close Steam first." }
    }

    // Reset the shader cache, with Undo.
    CButton {
        visible: card.sug.action === "reset_shader_cache"
        kind: card.cacheItem || card.waits ? "" : "primary"
        text: card.cacheItem ? "Undo (put the old cache back)" : "Reset shader cache"
        run: () => card.cacheItem ? App.undoChange(card.appId, card.cacheItem) : App.resetShaderCache(card.appId)
    }

    // A fix CachyPlay adds at start.
    WhyNote {
        visible: !!card.sug.fix
        summary: "Show the technical setting"
        body: card.sug.fix ? Object.keys(card.sug.fix.env).map(k => k + "=" + card.sug.fix.env[k]).concat(card.sug.fix.args).join(" ") : ""
    }
    Para {
        visible: !!card.sug.fix && !!card.sug.in_steam && !card.applied
        say: "Already in your Steam launch options, so there's nothing for CachyPlay to add."
    }
    Flow {
        visible: !!card.sug.fix && !(card.sug.in_steam && !card.applied)
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.smallSpacing
        CButton {
            kind: card.applied || card.sug.try_again || card.waits ? "" : "primary"
            text: card.applied ? "Undo" : card.sug.try_again ? "Try again" : App.busy ? "Applying…" : "Apply fix"
            enabled: !App.busy
            run: () => card.applied ? App.undoChange(card.appId, card.applied)
                     : card.sug.try_again ? App.tryAgain(card.appId, card.sug.id) : App.applyFix(card.appId, card.sug.id)
        }
        CButton {
            visible: card.sug.status === "worked" && !!card.ins && !!card.ins.share_urls && !!card.ins.share_urls[card.sug.id]
            text: "Share that this worked"
            tip: "Opens a GitHub page you can read before sending. It helps make this a tested fix for everyone."
            run: () => App.openUrl(card.ins.share_urls[card.sug.id])
        }
    }
}
