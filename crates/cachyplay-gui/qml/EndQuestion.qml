// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// "How did it end?": three answers, then what exactly was seen, only when something went wrong.
// Shown in its own small window when a game closes (EndWindow) and in the main one (EndDialog).
ColumnLayout {
    id: ask
    // { app_id, name, start, when, secs, long, after }
    property var q: null
    // "" (the first question), "bad" (froze or crashed) or "poor" (ran badly).
    property string step: ""
    // Answers can be pressed: not in the first moment, so a key or click meant for the game isn't one.
    property bool armed: true
    signal finished()
    readonly property bool longRun: !!q && q.long
    readonly property var first: [
        longRun ? ["fine", "It ran fine", "I quit when I was done"] : ["quit", "I closed it myself", "Nothing was wrong"],
        [">bad", "It froze or crashed", "The picture stopped, stayed black, or the game closed by itself"],
        [">poor", "It ran badly", "Stutter, graphics glitches or lag"]
    ]
    readonly property var more: ({
        bad: ["froze", "black_screen", "crash"],
        poor: ["stutter", "glitches", "network"]
    })
    readonly property var answers: step === "" ? first : more[step].map(k => [k, Words.noteText(k), ""])
    spacing: Kirigami.Units.largeSpacing

    function fresh(question) { q = question; step = "" }
    function pick(kind) {
        if (kind[0] === ">") { step = kind.slice(1); return }
        App.setRunNote(q.app_id, q.start, kind).then(() => App.toast("Saved. You can change it in History.", "success"))
        finished()
    }
    /* A controller in the small window: up and down move, A chooses, B goes back or closes. */
    function pad(button) {
        const list = []
        for (let i = 0; i < choices.count; i++) list.push(choices.itemAt(i))
        list.push(leave)
        const at = list.findIndex(x => x.activeFocus)
        if (button === "up" || button === "down")
            list[at < 0 ? 0 : (at + (button === "down" ? 1 : list.length - 1)) % list.length].forceActiveFocus(Qt.TabFocusReason)
        else if (button === "a" && at >= 0 && list[at].enabled) list[at].clicked()
        else if (button === "b") leave.clicked()
    }

    Kirigami.Heading {
        text: !ask.q ? "" : ask.step === "bad" ? "What did you see?" : ask.step === "poor" ? "What was wrong?" : "How did " + ask.q.name + " end?"
        level: 2
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }
    Para {
        say: !ask.q ? "" : ask.step !== "" ? "Each has a different cause, so this helps CachyPlay pick the right fix."
            : ask.longRun ? "You played for " + Words.duration(ask.q.secs) + ". No crash was logged, but a frozen picture often leaves nothing in the logs."
            : "It closed after " + Words.duration(ask.q.secs) + (ask.q.after ? ", right after \"" + ask.q.after + "\" went on. Your answer decides whether that counts against it." : ".")
    }
    Repeater {
        id: choices
        model: ask.answers
        QQC2.Button {
            id: choice
            required property var modelData
            objectName: "answer-" + modelData[0]
            Layout.fillWidth: true
            enabled: ask.armed && !App.busy
            Accessible.name: modelData[1]
            Accessible.description: modelData[2]
            padding: Kirigami.Units.largeSpacing
            onClicked: ask.pick(modelData[0])
            Keys.onReturnPressed: clicked()
            Keys.onEnterPressed: clicked()
            contentItem: ColumnLayout {
                spacing: 0
                Para { say: choice.modelData[1]; strong: true }
                Para { visible: say !== ""; say: choice.modelData[2]; small: true }
            }
        }
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.topMargin: Kirigami.Units.smallSpacing
        NavLink {
            id: leave
            text: ask.step !== "" ? "Back" : "Ask me later"
            run: () => { if (ask.step !== "") ask.step = ""; else ask.finished() }
        }
        Item { Layout.fillWidth: true }
        NavLink {
            text: "Say it in your own words"
            run: () => {
                const it = ask.q
                ask.finished()
                App.ui.showStart(it.app_id, it.start)
            }
        }
    }
}
