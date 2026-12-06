// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The CachyPlay switch for one game, with what it means right now.
Card {
    id: card
    objectName: "switchCard"
    property var d: null
    readonly property var s: d ? d.summary : ({})
    readonly property string blocked: { void App.rev; return App.editBlocked() }
    readonly property bool notInstalled: !!App.overview && !App.overview.installed_cli
    readonly property bool canQueue: !!(blocked && App.overview && App.overview.steam && App.overview.steam.can_queue)
    readonly property bool canToggle: (!blocked || canQueue) && !(notInstalled && !s.enabled)
    readonly property bool fixInSteam: !!(d && d.fix_home && d.fix_home.in_steam && !s.enabled)
    readonly property bool otherWaiting: !!s.waiting && !s.waiting.startsWith("Turn CachyPlay")
    Layout.preferredWidth: Kirigami.Units.gridUnit * 14
    Layout.fillWidth: false
    lead: !!s.enabled
    spacing: Kirigami.Units.smallSpacing
    readonly property string note: !d ? ""
        : s.via_compat_tool ? "On: set in Steam's Compatibility menu"
        : otherWaiting ? "A change waits for Steam to close"
        : s.waiting ? s.waiting.replace(/ for .*$/, "") + " when Steam closes"
        : canQueue ? (s.enabled ? "On for this game" : "Off for this game")
        : blocked ? "Close Steam to change"
        : notInstalled && !s.enabled ? "Install CachyPlay first"
        : s.removed_in_steam ? "Off: Steam's launch options were edited"
        : fixInSteam ? "Off: the fix is in Steam"
        : s.enabled ? (d.fix_home && d.fix_home.by_cachyplay ? "On: adds this game's fix" : "On for this game")
        : "Off for this game"
    RowLayout {
        Layout.fillWidth: true
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            QQC2.Label { text: "CachyPlay"; font.weight: Font.Bold }
            Para { say: card.note; muted: true; small: true }
        }
        QQC2.Switch {
            // On through Steam's Compatibility menu: Steam's own setting turns it off.
            checked: card.s.via_compat_tool ? true : !!card.s.enabled
            enabled: card.s.via_compat_tool ? false : card.canToggle && !App.busy && !card.otherWaiting
            Accessible.name: "CachyPlay for " + card.s.name
            QQC2.ToolTip.visible: hovered && QQC2.ToolTip.text !== ""
            QQC2.ToolTip.text: card.s.via_compat_tool ? "To turn it off, pick a Proton for the game in Steam: Properties > Compatibility."
                             : card.otherWaiting ? card.s.waiting + ". Cancel it to use the switch." : ""
            onToggled: App.setEnabled(card.s.app_id, card.s.waiting ? card.s.waiting.startsWith("Turn CachyPlay off") : !card.s.enabled)
        }
    }
    NavLink { visible: !!card.s.waiting; text: "Cancel"; run: () => App.cancelWaiting(card.s.app_id) }
}
