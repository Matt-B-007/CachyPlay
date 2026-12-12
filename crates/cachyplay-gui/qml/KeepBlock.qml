// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// "Keep this fix in Steam", its Undo, or that Steam already has it.
ColumnLayout {
    id: block
    property var d: null
    property var home: ({})
    readonly property var s: d ? d.summary : ({})
    readonly property bool waiting: !!s.waiting && s.waiting.startsWith("Keep ")
    readonly property bool queue: { void App.rev; return Facts.canQueueNow() }
    readonly property string blocked: { void App.rev; return Facts.editBlocked() }
    Layout.fillWidth: true
    spacing: Kirigami.Units.smallSpacing
    QQC2.Label {
        text: block.home.can_undo ? "Kept in Steam" : block.home.in_steam ? "What to do" : "Want it without CachyPlay?"
        color: Colors.muted
        font.weight: Font.DemiBold
    }
    Para {
        say: block.home.can_undo
            ? (block.home.by_cachyplay
               ? "The fix is in Steam's launch options, and CachyPlay is on too (it never adds the same fix twice). Undo takes the fix back out of Steam."
               : "Steam adds the fix itself, so " + block.s.name + " works with CachyPlay off. Undo puts everything back the way it was.")
            : block.home.in_steam ? "Nothing. Steam adds the fix itself, so " + block.s.name + " works with CachyPlay on or off."
            : block.waiting ? "Waiting for Steam to close. The fix goes into Steam's launch options the moment it exits."
            : "Keep the fix in Steam. " + block.s.name + " keeps working with CachyPlay off. Undo puts it back."
    }
    Flow {
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.smallSpacing
        CButton {
            visible: !!block.home.can_undo
            text: block.queue ? "Undo when Steam closes" : "Undo"
            enabled: !block.blocked || block.queue
            run: () => App.keepInSteam(block.s.app_id, false)
        }
        CButton {
            visible: !block.home.can_undo && !block.home.in_steam && block.waiting
            text: "Cancel"
            run: () => App.cancelWaiting(block.s.app_id)
        }
        CButton {
            visible: !block.home.can_undo && !block.home.in_steam && !block.waiting
            kind: "primary"
            text: block.queue ? "Keep in Steam when it closes" : "Keep this fix in Steam"
            enabled: (!block.blocked || block.queue) && !block.s.waiting
            tip: block.blocked && !block.queue ? block.blocked : ""
            run: () => App.keepInSteam(block.s.app_id, true)
        }
        CButton { text: "Report a problem"; tip: "Save a bug report for this game"; run: () => App.ui.openReport({ appId: block.s.app_id }) }
    }
    WhyNote {
        visible: !block.home.can_undo && !block.home.in_steam && !!block.home.launch_options
        summary: "What Steam's launch options become"
        body: block.home.launch_options || ""
    }
}
