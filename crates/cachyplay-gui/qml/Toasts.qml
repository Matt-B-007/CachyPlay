// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Messages in the bottom corner, above dialogs too. At most three; a message with a button
// (Undo, Apply now) stays 12 seconds, others 6. A newer message with a button replaces older
// ones that have buttons: those belong to a moment that has passed. When CachyPlay itself fails,
// the message offers Report.
QQC2.Popup {
    id: toasts
    parent: QQC2.Overlay.overlay
    x: parent ? parent.width - width - Kirigami.Units.gridUnit : 0
    y: parent ? parent.height - height - Kirigami.Units.gridUnit : 0
    z: 1000
    width: Kirigami.Units.gridUnit * 24
    padding: 0
    modal: false
    focus: false
    closePolicy: QQC2.Popup.NoAutoClose
    background: null
    visible: list.count > 0
    property int nextKey: 1

    ListModel { id: list }
    property var actions: ({})

    function show(text, kind, action) {
        if (kind === "error" && !action) action = { label: "Report", run: () => App.ui.openReport({ appId: App.selected, problem: text }) }
        for (let i = list.count - 1; i >= 0; i--) if (list.get(i).hasAction) list.remove(i)
        while (list.count >= 3) list.remove(0)
        const key = nextKey++
        actions[key] = action
        list.append({ key: key, text: Words.possessives(text), kind: kind || "info", hasAction: !!action, label: action ? action.label : "" })
        return key
    }
    function drop(key) {
        for (let i = 0; i < list.count; i++) if (list.get(i).key === key) { list.remove(i); break }
        delete actions[key]
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.smallSpacing
        Repeater {
            model: list
            Rectangle {
                id: msg
                required property int key
                required property string text
                required property string kind
                required property bool hasAction
                required property string label
                readonly property color tint: kind === "error" ? Colors.bad : kind === "success" ? Colors.good : kind === "warning" ? Colors.warn : Colors.info
                Layout.fillWidth: true
                implicitHeight: row.implicitHeight + Kirigami.Units.largeSpacing * 2
                radius: Kirigami.Units.cornerRadius
                color: Colors.card
                border.width: 1
                border.color: tint
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text
                Timer { running: true; interval: msg.hasAction ? 12000 : 6000; onTriggered: toasts.drop(msg.key) }
                RowLayout {
                    id: row
                    anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter; margins: Kirigami.Units.largeSpacing }
                    Rectangle { implicitWidth: 4; Layout.fillHeight: true; radius: 2; color: msg.tint }
                    QQC2.Label { text: msg.text; wrapMode: Text.Wrap; Layout.fillWidth: true }
                    CButton {
                        visible: msg.hasAction
                        text: msg.label
                        run: () => { const a = toasts.actions[msg.key]; toasts.drop(msg.key); if (a) a.run() }
                    }
                    QQC2.ToolButton {
                        icon.name: "window-close"
                        display: QQC2.AbstractButton.IconOnly
                        text: "Close"
                        onClicked: toasts.drop(msg.key)
                    }
                }
            }
        }
    }
}
