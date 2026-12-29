// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The top of a game: cover, name, status chip, what to do now, what it runs on, and the
// CachyPlay switch (the one way to turn CachyPlay on or off for a game). In a narrow window the
// switch moves under the name, so the name, status and next step keep room to read.
GridLayout {
    id: head
    property var d: null
    property var listed: null
    property var ins: null
    // On the tabs after Overview only the name, status and switch, so the tab itself has room.
    property bool slim: false
    readonly property var s: d ? d.summary : listed
    readonly property string appId: listed ? listed.app_id : ""
    readonly property var sum: ins ? ins.summary : null
    readonly property var p: ins ? ins.progress : null
    readonly property var rating: { void App.rev; return App.protondb[appId] || null }
    readonly property string label: { void App.rev; return d ? Facts.stageLabel(appId) : "" }
    readonly property string chipLight: label ? Facts.stageLight(appId, sum ? sum.light : (s ? s.light : "grey")) : (listed ? listed.light : "grey")
    readonly property int playing: { void App.rev; return Facts.livePlaying(appId) }
    readonly property bool testing: Facts.testingStage(p)
    readonly property bool briefShows: { void App.rev; return App.tab === "overview" && !!ins && !!sum && Facts.needsAction(ins) }
    // Cover (7) + switch (15) + at least 14 grid units for the name and status.
    // From the space it's placed in, not its own width (which depends on the column count).
    readonly property bool narrow: (parent ? parent.width : width) < Kirigami.Units.gridUnit * 36
    columns: slim || narrow ? 2 : 3
    columnSpacing: Kirigami.Units.gridUnit
    rowSpacing: Kirigami.Units.gridUnit

    CoverArt {
        visible: !head.slim
        Layout.row: 0
        Layout.column: 0
        Layout.rowSpan: head.narrow ? 2 : 1
        Layout.preferredWidth: Kirigami.Units.gridUnit * 7
        Layout.preferredHeight: Kirigami.Units.gridUnit * 10.5
        Layout.alignment: Qt.AlignTop
        appId: head.appId
        name: head.s ? head.s.name : ""
    }

    ColumnLayout {
        Layout.row: 0
        Layout.column: head.slim ? 0 : 1
        Layout.columnSpan: head.slim && head.narrow ? 2 : 1
        Layout.fillWidth: true
        Layout.alignment: Qt.AlignTop
        spacing: head.slim ? Kirigami.Units.smallSpacing : Kirigami.Units.largeSpacing
        Kirigami.Heading {
            text: head.s ? Words.possessives(head.s.name) : ""
            level: head.slim ? 2 : 1
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            Pill {
                tint: Colors.light(head.chipLight)
                strong: true
                text: head.label || (head.listed ? Words.statusText(head.listed) : "")
            }
            Pill { visible: Words.storeTag(head.appId) !== ""; text: Words.storeTag(head.appId) }
            Pill { visible: head.playing >= 0; tint: Colors.good; text: "Playing now" }
            CButton {
                visible: !!head.rating
                flat: true
                text: head.rating ? "ProtonDB: " + head.rating.tier : ""
                tip: head.rating ? head.rating.meaning + " (" + head.rating.reports + " reports on ProtonDB)" : ""
                run: () => App.openUrl(head.rating.url)
            }
        }

        // The one sentence under the title: what to do now.
        ColumnLayout {
            objectName: "headStatus"
            // While it's being played, on every tab: "It's frozen: close it" is here.
            visible: !!head.ins && !!head.d && !!head.sum && head.nextText() !== "" && (!head.slim || head.playing >= 0)
            Layout.fillWidth: true
            spacing: Kirigami.Units.smallSpacing
            Para { say: head.nextText(); visible: say !== "" }
            WhyNote {
                visible: head.testing && head.playing < 0
                summary: head.p ? "Why " + Words.duration(head.p.needed_secs) + "?" : ""
                body: head.p ? (head.p.needed_why || "A clean run is " + head.p.needed_text + ".") : ""
            }
            // A frozen game can't be quit from inside. Steam's own games only: CachyPlay finds
            // their programs by Steam's number.
            CButton {
                objectName: "closeFrozen"
                visible: head.playing >= 0 && Words.launcherName(head.appId) === "Steam"
                text: "It's frozen: close it"
                tip: "Ends the game and writes down that it froze"
                enabled: !App.busy
                run: () => App.closeFrozen(head.appId, head.s ? head.s.name : "this game")
            }
        }

        // One button for everything CachyPlay can find out about this game.
        CButton {
            objectName: "checkGame"
            visible: !!head.d && !!head.ins && !head.slim
            icon.name: "search"
            text: "Check this game"
            tip: "Reads everything again (errors, heat, Proton, updates, this PC), asks what only you know, and says what to do"
            run: () => App.ui.openCheck(head.appId, head.s ? head.s.name : "this game")
        }

        // The setup line, then the engine. The line takes the width its words need (up to the whole
        // width, wrapping beyond that); the engine goes after it, or below when there's no room.
        Flow {
            id: facts
            visible: !!head.ins && !!head.d && !head.slim
            spacing: Kirigami.Units.largeSpacing
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            Layout.preferredHeight: childrenRect.height
            Para {
                muted: true
                small: true
                width: Math.min(implicitWidth, facts.width)
                say: head.ins && head.d ? (Facts.setupLine(head.ins) || Facts.headFacts(head.d, head.ins)) : ""
            }
            // "Unity 6", "Godot 4.3": the engine found in the game's files. Click for what that
            // means for launch options.
            QQC2.ToolButton {
                id: engine
                readonly property var e: head.ins ? head.ins.engine : null
                visible: !!e
                icon.name: "cpu"
                text: e ? (e.version ? e.name + " " + e.version : e.name) : ""
                display: QQC2.AbstractButton.TextBesideIcon
                Accessible.name: "Engine: " + text
                onClicked: enginePop.open()
                QQC2.Popup {
                    id: enginePop
                    y: engine.height
                    width: Kirigami.Units.gridUnit * 20
                    padding: Kirigami.Units.largeSpacing
                    contentItem: ColumnLayout {
                        Para { say: engine.e ? engine.e.about : "" }
                        Para { say: "Found from the game's files."; muted: true }
                    }
                }
            }
        }
    }

    SwitchCard {
        slim: head.slim
        visible: !!head.d
        Layout.row: head.narrow ? 1 : 0
        Layout.column: head.slim ? (head.narrow ? 0 : 1) : head.narrow ? 1 : 2
        Layout.columnSpan: head.slim && head.narrow ? 2 : 1
        Layout.fillWidth: head.narrow
        Layout.alignment: Qt.AlignTop
        d: head.d
    }

    function nextText() {
        if (!d || !sum) return ""
        const sm = d.summary
        if (playing >= 0) {
            const mins = Math.max(0, Math.round(playing / 60))
            if (testing && !p.playing_counts) return "Playing now, " + mins + " min in. " + Words.notCountingText(sm) + "."
            if (testing) {
                return playing >= p.needed_secs
                    ? "Playing now, " + mins + " min in. This run is clean: it counts once you quit."
                    : "Playing now, " + mins + " min in. Keep playing: " + Math.ceil((p.needed_secs - playing) / 60) + " more min and this run counts."
            }
            return "Playing now, " + mins + " min in."
        }
        if (testing) {
            const left = Math.max(1, 3 - p.clean_runs)
            const dur = Words.duration(p.needed_secs)
            return "Play " + dur + " without a crash" + (left === 1 ? " once more" : ", " + left + " more times (about " + Words.duration(left * Math.round(p.needed_secs / 60) * 60) + " of play)") + ", and the fix is confirmed."
        }
        if (p && p.stage === "works_with_fix") return "Nothing to do: it works with the fix in place."
        if (!sm.enabled && ["grey", "green"].indexOf(sum.light) >= 0)
            return "Nothing to do."
        if (["grey", "green"].indexOf(sum.light) >= 0) return "Nothing to do. CachyPlay checks every start."
        // The brief right below says what happened and what to do; it isn't said twice.
        if (briefShows) return ""
        return sum.todo || sum.what
    }
}
