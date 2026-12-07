// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Which Proton to start on, before a start has shown which works: the suggestion, how sure it is,
// and why. Nothing changes until the button is pressed.
Card {
    id: card
    property string appId: ""
    property var pick: null
    // The Proton the game is set to now, if known (then the button isn't needed).
    property string current: ""
    readonly property bool already: !!pick && current !== "" && current === pick.tool
    visible: !!pick
    title: pick && pick.linux_version ? "If you play the Windows version" : "Which Proton to start on"

    RowLayout {
        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing
        Para { strong: true; say: card.pick ? card.pick.display : "" }
        Pill {
            text: !card.pick ? "" : card.pick.sure === "likely" ? "Likely" : card.pick.sure === "possible" ? "Possible" : "No evidence yet"
            tint: card.pick && card.pick.sure === "likely" ? Colors.good : Colors.muted
        }
        Item { Layout.fillWidth: true }
    }
    Repeater {
        model: App.keep(card, "ProtonPickCard.reasons", card.pick ? card.pick.reasons : [])
        Para { required property var modelData; say: "• " + modelData }
    }
    Para {
        visible: !!card.pick && card.pick.blocked
        say: "Its anti-cheat blocks Linux players online, so no Proton will get it into online matches."
        color: Colors.bad
    }
    // The button, then the note (beside it when there's room, below when there isn't). In a
    // flowing row the button is never wider than the card, whatever width the style reports, so
    // it can't push the card wider than the page.
    Flow {
        id: actions
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        Layout.preferredHeight: childrenRect.height
        spacing: Kirigami.Units.largeSpacing
        CButton {
            visible: !card.already
            width: Math.min(implicitWidth, actions.width)
            kind: "primary"
            icon.name: "run-build"
            text: card.pick ? "Use " + card.pick.display : ""
            run: () => App.compatAction("switch_compat_tool", { app_id: card.appId, name: card.pick.tool })
        }
        Para {
            visible: card.already
            width: Math.min(implicitWidth, actions.width)
            muted: true
            say: "The game is set to it already."
        }
        Para {
            visible: !card.already
            width: Math.min(implicitWidth, actions.width)
            muted: true
            small: true
            say: "Nothing changes until you press the button."
        }
    }
}
