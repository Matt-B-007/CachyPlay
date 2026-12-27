// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Help a friend, in place of the games: the friends on the left, one friend's case on the right.
// What a friend sends is read as text on this PC, and kept apart from your own games.
Item {
    id: page
    property var list: []
    property var reports: []
    property var v: null
    property bool busy: false
    readonly property var f: v ? v.friend : null
    readonly property var e: v ? v.explained : null

    // What's typed belongs to the friend it was typed for.
    readonly property string who: f ? f.id : ""
    onWhoChanged: { pasted.text = ""; clearTest() }
    function clearTest() { proton.text = ""; settings.text = ""; minutes.value = 0 }

    function opened() {
        refresh().then(() => { if (!v && list.length) show(list[0][0]) })
        scroller.contentItem.contentY = 0
    }
    function refresh() {
        return App.call("friends").then(r => { page.list = r.list; page.reports = r.reports }, App.fail)
    }
    function show(id) { return use("friend_view", { id: id }) }
    /* Run a command that answers with the friend's case, and show it. */
    function use(cmd, args, done) {
        busy = true
        return App.call(cmd, args).then(r => { page.v = r; if (done) App.toast(done, "success"); return true }, m => { App.toast(m, "error"); return false })
            .then(ok => { busy = false; return ok })
    }
    function start() {
        const game = gameBox.editText.trim()
        const mine = Facts.games().find(g => g.name.toLowerCase() === game.toLowerCase())
        use("friend_new", { name: nameBox.text, app_id: mine ? mine.app_id : "", game: game }).then(ok => {
            if (ok) { nameBox.text = ""; refresh() }
        })
    }
    function paste() {
        use("friend_paste", { id: f.id, text: pasted.text }, "Read. See what it looks like below.").then(ok => { if (ok) pasted.text = "" })
    }
    function openReport(path) { use("friend_report", { id: f.id, path: path }, "Read their report.") }
    function addTest(result) {
        use("friend_test", { id: f.id, test: { at: "", proton: proton.text, settings: settings.text, result: result, minutes: minutes.value } }).then(ok => { if (ok) page.clearTest() })
    }
    function remove() {
        const id = f.id
        App.ui.confirm("Delete " + f.name + "?", "Everything they sent and every test you wrote down for them is deleted. Your own games aren't touched.", "Delete").then(ok => {
            if (!ok) return
            App.call("friend_delete", { id: id }).then(() => { page.v = null; return refresh() }, App.fail)
        })
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0
        // A plain column: friends come and go while it's open, and each part is as tall as it is.
        Column {
            id: side
            Layout.preferredWidth: Kirigami.Units.gridUnit * 12
            Layout.maximumWidth: Kirigami.Units.gridUnit * 12
            Layout.fillWidth: false
            Layout.fillHeight: true
            Layout.margins: Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing
            CButton { icon.name: "go-previous"; text: "Back to games"; tip: "Back to games (Esc)"; run: () => App.ui.showGames() }
            Repeater {
                model: App.keep(side, "FriendsPage.qml:friends", page.list)
                QQC2.ItemDelegate {
                    required property var modelData
                    width: side.width
                    highlighted: !!page.f && page.f.id === modelData[0]
                    Accessible.name: modelData[1] + ", " + modelData[2]
                    onClicked: page.show(modelData[0])
                    contentItem: ColumnLayout {
                        spacing: 0
                        // One line each, shortened with "…": the list's width is fixed.
                        QQC2.Label { text: modelData[1]; font.weight: Font.DemiBold; elide: Text.ElideRight; Layout.fillWidth: true; color: Colors.text }
                        QQC2.Label { text: modelData[2]; font.pointSize: Kirigami.Theme.smallFont.pointSize; elide: Text.ElideRight; Layout.fillWidth: true; color: Colors.muted }
                    }
                }
            }
            CButton { visible: !!page.v; icon.name: "list-add"; text: "Another friend"; run: () => { page.v = null } }
        }
        Kirigami.Separator { Layout.fillHeight: true }

        QQC2.ScrollView {
            id: scroller
            Layout.fillWidth: true
            Layout.preferredWidth: Kirigami.Units.gridUnit // fills; not sized by itself (no loop)
            Layout.fillHeight: true
            contentWidth: availableWidth
            ColumnLayout {
                width: scroller.availableWidth
                spacing: Kirigami.Units.gridUnit
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.margins: Kirigami.Units.gridUnit
                    spacing: Kirigami.Units.gridUnit
                    Kirigami.Heading { text: page.f ? page.f.name + " · " + page.f.game : "Help a friend"; level: 1; wrapMode: Text.Wrap; Layout.fillWidth: true }

                    // Nobody yet, or one more.
                    Card {
                        visible: !page.v
                        lead: true
                        title: "Who are you helping?"
                        Para { say: "Your friend runs a command and sends you what it prints. CachyPlay explains it, picks the next thing to try and writes your reply. They don't need CachyPlay." }
                        QQC2.Label { text: "What you call them" }
                        QQC2.TextField {
                            id: nameBox
                            Layout.fillWidth: true
                            maximumLength: 60
                            Accessible.name: "What you call them"
                            placeholderText: "Only you see this"
                            onAccepted: page.start()
                        }
                        QQC2.Label { text: "The game" }
                        QQC2.ComboBox {
                            id: gameBox
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            editable: true
                            Accessible.name: "The game"
                            // Nothing picked at first: the wrong game would go unnoticed.
                            onCountChanged: Qt.callLater(() => { gameBox.currentIndex = -1; gameBox.editText = "" })
                            model: { void App.rev; return App.keep(gameBox, "games", Facts.games().map(g => g.name).sort()) }
                        }
                        Para { muted: true; small: true; say: "Pick it from your games, or type another one. With one of yours, CachyPlay can compare the two of you." }
                        CButton { kind: "primary"; text: "Start"; enabled: !page.busy && nameBox.text.trim() !== "" && gameBox.editText.trim() !== ""; run: () => page.start() }
                        Para { muted: true; small: true; say: "Everything stays on this PC. What they send is only read, never run. PC names, addresses and IDs are left out, and none of it touches your own games." }
                    }

                    // 1. What to ask for.
                    Card {
                        visible: !!page.v
                        title: "1. Send them this"
                        Para { say: "What to run while they play, what to run when it goes wrong, and four questions. The commands only read; they change nothing." }
                        CButton { kind: page.e && page.e.sure === "not enough to say" ? "primary" : ""; text: "Copy the message"; run: () => App.ui.copyText(page.v.ask, "Copied. Paste it into your chat with them.") }
                        WhyNote { summary: "Show the message"; body: page.v ? page.v.ask : "" }
                    }

                    // 2. What came back.
                    Card {
                        visible: !!page.v
                        title: "2. Paste what they sent"
                        QQC2.ScrollView {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            Layout.preferredHeight: Kirigami.Units.gridUnit * 7
                            QQC2.TextArea {
                                id: pasted
                                wrapMode: TextEdit.Wrap
                                textFormat: TextEdit.PlainText
                                font: Kirigami.Theme.fixedWidthFont
                                Accessible.name: "What they sent"
                                placeholderText: "Everything the command printed"
                            }
                        }
                        CButton { kind: "primary"; text: "Read it"; enabled: !page.busy && pasted.text.trim() !== ""; run: () => page.paste() }
                        Para { muted: true; say: "They have CachyPlay? Drop their bug report (the .zip) anywhere on this page" + (page.reports.length ? ", or open it from your Downloads:" : ", or save it in your Downloads folder and open this page again.") }
                        Flow {
                            visible: page.reports.length > 0
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                            spacing: Kirigami.Units.smallSpacing
                            Repeater {
                                model: App.keep(parent, "FriendsPage.qml:reports", page.reports)
                                CButton { required property var modelData; text: modelData[0].replace("cachyplay-bug-", "").replace(".zip", ""); tip: modelData[0]; enabled: !page.busy; run: () => page.openReport(modelData[1]) }
                            }
                        }
                    }

                    // 3. What it means.
                    Card {
                        visible: !!page.v
                        lead: true
                        title: "What it looks like"
                        Flow {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                            Pill { text: page.e ? Words.capitalise(page.e.sure) : ""; strong: true; tint: page.e && page.e.sure === "likely" ? Colors.good : page.e && page.e.sure === "possible" ? Colors.warn : Colors.muted }
                        }
                        Para { say: page.e ? page.e.what : ""; strong: true }
                        Repeater { model: App.keep(parent, "FriendsPage.qml:why", page.e ? page.e.why : []); Para { required property var modelData; say: "• " + modelData } }
                        Kirigami.Heading { visible: !!page.e && page.e.compared.length > 0; text: "Next to your own game"; level: 4 }
                        Repeater { model: App.keep(parent, "FriendsPage.qml:compared", page.e ? page.e.compared : []); Para { required property var modelData; say: "• " + modelData } }
                        Kirigami.Heading { visible: !!page.e && page.e.missing.length > 0; text: "Still missing"; level: 4 }
                        Repeater { model: App.keep(parent, "FriendsPage.qml:missing", page.e ? page.e.missing : []); Para { required property var modelData; muted: true; say: "• " + modelData } }
                        Kirigami.Heading { text: "Next"; level: 4 }
                        Para { say: page.e ? page.e.next : "" }
                        Flow {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                            spacing: Kirigami.Units.smallSpacing
                            CButton { kind: page.e && page.e.sure !== "not enough to say" ? "primary" : ""; text: "Copy a reply for them"; run: () => App.ui.copyText(page.e.reply, "Copied. Read it through, then paste it into your chat.") }
                            CButton { text: "Copy everything"; tip: "The whole case as text, without their name, for someone who can help further"; run: () => App.ui.copyText(page.v.all, "Copied. Their name isn't in it.") }
                        }
                        WhyNote { summary: "Show the reply"; body: page.e ? page.e.reply : "" }
                    }

                    // 4. Every test, so none is done twice.
                    Card {
                        visible: !!page.v
                        title: "What they tried"
                        Repeater {
                            model: App.keep(parent, "FriendsPage.qml:tests", page.v ? page.v.tests : [])
                            RowLayout {
                                required property var modelData
                                Layout.fillWidth: true
                                spacing: Kirigami.Units.largeSpacing
                                Rectangle {
                                    implicitWidth: Kirigami.Units.smallSpacing * 2
                                    implicitHeight: implicitWidth
                                    radius: width / 2
                                    color: modelData[2] === "fine" ? Colors.good : modelData[2] === "unsure" ? Colors.unknown : Colors.bad
                                }
                                Para { say: modelData[1] }
                                CButton { flat: true; text: "Remove"; run: () => page.use("friend_remove_test", { id: page.f.id, at: modelData[0] }) }
                            }
                        }
                        Para { visible: !!page.v && page.v.tests.length === 0; muted: true; say: "Nothing written down yet." }
                        Kirigami.Heading { text: "Add one"; level: 4 }
                        GridLayout {
                            Layout.fillWidth: true
                            columns: (parent ? parent.width : width) > Kirigami.Units.gridUnit * 34 ? 2 : 1
                            columnSpacing: Kirigami.Units.largeSpacing
                            QQC2.TextField { id: proton; Layout.fillWidth: true; Layout.preferredWidth: 1; maximumLength: 60; placeholderText: "Proton, for example Proton 10.0-4"; Accessible.name: "Which Proton" }
                            QQC2.TextField { id: settings; Layout.fillWidth: true; Layout.preferredWidth: 1; maximumLength: 200; placeholderText: "Anything else: async compute off"; Accessible.name: "Other settings" }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            QQC2.Label { text: "Minutes played" }
                            QQC2.SpinBox { id: minutes; from: 0; to: 1440; stepSize: 5; value: 0; editable: true; Accessible.name: "Minutes played" }
                            Item { Layout.fillWidth: true }
                        }
                        Flow {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
                            spacing: Kirigami.Units.smallSpacing
                            Repeater {
                                model: [["fine", "It ran fine"], ["froze", "The picture froze"], ["crash", "It crashed"], ["unsure", "Not sure"]]
                                CButton { required property var modelData; text: modelData[1]; enabled: !page.busy; run: () => page.addTest(modelData[0]) }
                            }
                        }
                    }
                    CButton { visible: !!page.v; kind: "danger"; text: "Delete this friend…"; run: () => page.remove() }
                }
            }
        }
    }

    // A report dropped anywhere on the page.
    DropArea {
        anchors.fill: parent
        enabled: !!page.v
        keys: ["text/uri-list"]
        onDropped: drop => {
            const url = drop.urls.length ? String(drop.urls[0]) : ""
            if (url.startsWith("file://")) page.openReport(decodeURIComponent(url.slice(7)))
            drop.accept()
        }
    }
}
