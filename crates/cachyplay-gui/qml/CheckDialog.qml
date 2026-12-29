// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// "Check this game": reads everything again with one press, gives one answer, and asks what no
// log can tell. An answered question checks again by itself. The same check is what a bug
// report saves.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 38, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 700)
    height: Math.min(implicitHeight, parent ? parent.height - Kirigami.Units.gridUnit * 2 : 700)
    modal: true
    padding: Kirigami.Units.gridUnit
    property string appId: ""
    property string name: ""
    property var c: null
    property string error: ""
    property bool checking: false
    readonly property var ask: c ? c.ask : null

    function openFor(id, gameName) {
        appId = id
        name = gameName
        c = null
        wrote.text = ""
        open()
        look()
    }
    function look() {
        const id = appId
        checking = true
        error = ""
        return App.call("check_game", { app_id: id }).then(r => { if (id === dlg.appId) dlg.c = r }, e => { dlg.error = String(e) })
            .then(() => { checking = false })
    }
    // Where a line in the list leads, and what its link says.
    readonly property var places: ({ history: "See it in History", fixes: "See what to try", setup: "Write them down in Setup", pc: "See how to fix it" })
    function go(place) {
        close()
        if (place === "pc") { App.ui.openSettings("pc"); return }
        App.tab = place === "setup" ? "settings" : place
        App.touch()
    }
    /* Save an answer, then look again with it. */
    function answer(cmd, args) {
        checking = true
        return App.call(cmd, Object.assign({ app_id: appId }, args)).catch(App.fail).then(look).then(() => { page.contentItem.contentY = 0 }).then(() => App.afterChange(dlg.appId))
    }
    function said(kind, online) { answer("set_run_note", { start: ask.start, kind: kind, online: online }) }

    contentItem: QQC2.ScrollView {
        id: page
        contentWidth: availableWidth
        ColumnLayout {
            width: dlg.availableWidth
            spacing: Kirigami.Units.largeSpacing
            RowLayout {
                Layout.fillWidth: true
                Kirigami.Heading { text: Words.possessives("Checking " + dlg.name); level: 2; wrapMode: Text.Wrap; Layout.fillWidth: true }
                QQC2.BusyIndicator { running: dlg.checking; visible: running; implicitHeight: Kirigami.Units.iconSizes.medium; implicitWidth: implicitHeight }
            }
            Para { visible: !dlg.c && !dlg.error; muted: true; say: "Reading the driver's errors, the last starts, heat and memory, the Proton, recent updates and this PC…" }
            Para { visible: !!dlg.error; color: Colors.bad; say: dlg.error }

            // One answer.
            Card {
                visible: !!dlg.c
                edge: dlg.c && dlg.c.trouble ? Colors.warn : Colors.good
                title: "What it looks like"
                Pill { visible: !!dlg.c && dlg.c.sure !== ""; text: dlg.c ? dlg.c.sure : ""; strong: true; tint: dlg.c && dlg.c.sure === "Likely" ? Colors.good : dlg.c && dlg.c.sure === "Possible" ? Colors.warn : Colors.muted }
                Para { say: dlg.c ? dlg.c.what : ""; strong: true }
                Para { visible: !!dlg.c && !!dlg.c.why; say: dlg.c && dlg.c.why ? dlg.c.why : "" }
                Para { visible: !!dlg.c && !!dlg.c.by_itself; say: dlg.c && dlg.c.by_itself ? dlg.c.by_itself : "" }
                Kirigami.Heading { text: "Next"; level: 4 }
                Para { say: dlg.c ? dlg.c.next : "" }
                Para { visible: !!dlg.c && !!dlg.c.fix_label; muted: true; small: true; say: dlg.c && dlg.c.fix_label ? "Fix it tries: " + dlg.c.fix_label + ". You can undo it." : "" }
                Flow {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                    spacing: Kirigami.Units.smallSpacing
                    CButton { visible: !!dlg.c && !!dlg.c.fix_id && dlg.c.trouble; kind: "primary"; text: "Fix it"; enabled: !App.busy && !dlg.checking; run: () => { const id = dlg.appId; dlg.close(); App.fixIt(id) } }
                    CButton { visible: !!dlg.c && dlg.c.trouble; text: "Everything to try"; run: () => { dlg.close(); App.tab = "fixes"; App.touch() } }
                    CButton { text: "Save it as a bug report"; run: () => { const id = dlg.appId; dlg.close(); App.ui.openReport({ appId: id }) } }
                }
            }

            // Only what no log can tell.
            Card {
                visible: !!dlg.c && (!!dlg.ask || dlg.c.ask_settings)
                lead: true
                title: "Only you can tell"
                Para { muted: true; say: "Your answers can change the result above." }
                Para { visible: !!dlg.ask; muted: true; say: dlg.ask ? "The last start: " + dlg.ask.when + "." : "" }
                QQC2.Label { visible: !!dlg.ask && dlg.ask.ended; text: "How did it end?" }
                Flow {
                    visible: !!dlg.ask && dlg.ask.ended
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                    spacing: Kirigami.Units.smallSpacing
                    Repeater {
                        model: Words.noteChoices
                        CButton { required property var modelData; text: modelData[1]; enabled: !dlg.checking; run: () => dlg.said(modelData[0], null) }
                    }
                }
                QQC2.Label { visible: !!dlg.ask && dlg.ask.online; text: "Online or offline?" }
                Flow {
                    visible: !!dlg.ask && dlg.ask.online
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                    spacing: Kirigami.Units.smallSpacing
                    CButton { text: "Online"; enabled: !dlg.checking; run: () => dlg.said("", true) }
                    CButton { text: "Offline"; enabled: !dlg.checking; run: () => dlg.said("", false) }
                }
                QQC2.Label { visible: !!dlg.c && dlg.c.ask_settings; text: "Which settings do you use inside the game?" }
                RowLayout {
                    visible: !!dlg.c && dlg.c.ask_settings
                    Layout.fillWidth: true
                    QQC2.TextField {
                        id: wrote
                        Layout.fillWidth: true
                        maximumLength: 300
                        placeholderText: "For example: async compute off, max frame rate 240"
                        Accessible.name: "Settings inside the game"
                        onAccepted: if (text.trim()) dlg.answer("set_in_game", { text: text })
                    }
                    CButton { text: "Save"; enabled: !dlg.checking && wrote.text.trim() !== ""; run: () => dlg.answer("set_in_game", { text: wrote.text }) }
                }
            }

            // What was looked at, and what's missing.
            Card {
                visible: !!dlg.c
                title: "What CachyPlay looked at"
                Repeater {
                    model: App.keep(parent, "CheckDialog.qml:looked", dlg.c ? dlg.c.looked : [])
                    RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: Kirigami.Units.largeSpacing
                        Pill {
                            Layout.alignment: Qt.AlignTop
                            text: ({ ok: "Checked", found: "Look here", missing: "Missing" })[modelData.state]
                            among: ["Checked", "Look here", "Missing"]
                            strong: true
                            tint: modelData.state === "ok" ? Colors.good : modelData.state === "found" ? Colors.warn : Colors.muted
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 0
                            Para { say: modelData.what; strong: true }
                            Para { say: modelData.detail; muted: true }
                            NavLink { visible: !!modelData.place; text: dlg.places[modelData.place] || ""; run: () => dlg.go(modelData.place) }
                        }
                    }
                }
                CButton { visible: !!dlg.c && !!dlg.c.capture; text: "Get the detailed log on the next start"; enabled: !App.busy; run: () => { const id = dlg.appId, what = dlg.c.capture; dlg.close(); App.applyFix(id, what) } }
            }
            RowLayout {
                Layout.fillWidth: true
                Para { muted: true; small: true; say: "Checking changes nothing in the game or on this PC." }
                CButton { text: "Check again"; enabled: !dlg.checking; run: () => dlg.look() }
                CButton { text: "Close"; run: () => dlg.close() }
            }
        }
    }
}
