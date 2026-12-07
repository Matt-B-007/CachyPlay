// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A question with buttons: "Delete" / Cancel (confirm), or several answers (choose). Keyboard
// starts on Cancel, so Enter never crosses something off by accident.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 30, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 600)
    modal: true
    padding: Kirigami.Units.gridUnit
    property string heading: ""
    property string body: ""
    property var choices: []
    property string cancelLabel: "Cancel"
    property var done: null
    property var answer: null

    // Questions asked while one is open wait their turn, so every one gets answered.
    property var queue: []
    function ask(title, text, list, cancel) {
        if (visible || done) {
            return new Promise(function (resolve) {
                dlg.queue.push({ title: title, text: text, list: list, cancel: cancel, resolve: resolve })
            })
        }
        heading = title
        body = text
        choices = list
        cancelLabel = cancel
        answer = null
        return new Promise(function (resolve) {
            dlg.done = resolve
            dlg.open()
            cancelButton.forceActiveFocus()
        })
    }
    function confirm(title, text, okLabel) {
        return ask(title, text, [["ok", okLabel, "danger"]], "Cancel").then(v => v === "ok")
    }
    function choose(title, text, list, cancel) { return ask(title, text, list, cancel || "Cancel") }

    onClosed: {
        if (done) { const d = done; done = null; d(answer) }
        const next = queue.shift()
        if (next) ask(next.title, next.text, next.list, next.cancel).then(next.resolve)
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Heading { text: Words.possessives(dlg.heading); level: 2; wrapMode: Text.Wrap; Layout.fillWidth: true }
        Para { say: dlg.body }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            Layout.topMargin: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing
            layoutDirection: Qt.RightToLeft
            CButton {
                id: cancelButton
                text: dlg.cancelLabel
                run: () => { dlg.answer = null; dlg.close() }
            }
            Repeater {
                model: dlg.choices
                CButton {
                    required property var modelData
                    text: modelData[1]
                    kind: modelData[2] || ""
                    run: () => { dlg.answer = modelData[0]; dlg.close() }
                }
            }
        }
    }
}
