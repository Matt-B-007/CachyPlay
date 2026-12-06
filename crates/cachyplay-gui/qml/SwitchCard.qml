// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The CachyPlay switch for one game. Whether CachyPlay is on is said in large words ("On", green;
// "Off", grey), not left to the switch alone. A game set to CachyPlay in Steam's Compatibility
// menu shows that instead of a switch that can't be used. A change waiting for Steam to close says
// so, and the switch stays where the game really is until then.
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
    readonly property bool viaTool: !!s.via_compat_tool
    readonly property bool on: viaTool || !!s.enabled
    // "Turn CachyPlay on/off" waiting for Steam to close.
    readonly property bool turning: !!s.waiting && s.waiting.startsWith("Turn CachyPlay")
    readonly property bool otherWaiting: !!s.waiting && !turning
    Layout.preferredWidth: Kirigami.Units.gridUnit * 15
    Layout.fillWidth: false
    lead: on
    spacing: Kirigami.Units.smallSpacing
    readonly property string note: !d ? ""
        : viaTool ? "Through Steam's Compatibility menu. To turn it off, pick a Proton for the game there."
        : turning ? (s.waiting.startsWith("Turn CachyPlay on") ? "Turns on when Steam closes." : "Turns off when Steam closes.")
        : otherWaiting ? "A change waits for Steam to close."
        : blocked && !canQueue ? "Close Steam to change it."
        : notInstalled && !s.enabled ? "Install CachyPlay first."
        : s.removed_in_steam ? "Steam's launch options were edited, which took CachyPlay out."
        : fixInSteam ? "The fix is in Steam's launch options, so it works without CachyPlay."
        : s.enabled ? (d.fix_home && d.fix_home.by_cachyplay ? "It adds this game's fix and watches every start." : "It watches every start for crashes.")
        : "Turn it on and it watches every start for crashes."

    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            QQC2.Label { text: "CachyPlay"; color: Colors.muted }
            QQC2.Label {
                text: card.on ? "On" : "Off"
                font.pointSize: Kirigami.Theme.defaultFont.pointSize * 1.6
                font.weight: Font.Bold
                color: card.on ? Colors.good : Colors.muted
                Accessible.name: "CachyPlay is " + text.toLowerCase() + " for " + card.s.name
            }
        }
        QQC2.Switch {
            id: toggle
            visible: !card.viaTool
            // Always where the game really is; a request waiting for Steam doesn't move it.
            checked: !!card.s.enabled
            enabled: card.canToggle && !App.busy && !card.otherWaiting && !card.turning
            Accessible.name: (card.s.enabled ? "Turn off CachyPlay for " : "Turn on CachyPlay for ") + card.s.name
            QQC2.ToolTip.visible: hovered && QQC2.ToolTip.text !== ""
            QQC2.ToolTip.text: card.otherWaiting ? card.s.waiting + ". Cancel it to use the switch." : card.blocked && !card.canQueue ? card.blocked : ""
            onToggled: {
                const want = checked
                // Back to following the game's real state; the change shows once it's made.
                checked = Qt.binding(() => !!card.s.enabled)
                App.setEnabled(card.s.app_id, want)
            }
        }
    }
    Para { say: card.note; muted: true; small: true }
    NavLink { visible: !!card.s.waiting; text: "Cancel the waiting change"; run: () => App.cancelWaiting(card.s.app_id) }
}
