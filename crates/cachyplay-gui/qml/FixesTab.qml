// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The Fixes tab: what's applied now (each with Undo), how the cause is being narrowed down, every
// suggestion, most likely first, what's ruled out, and how this game differs from ones that work.
ColumnLayout {
    id: tab
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property string appId: s.app_id
    readonly property var list: ins ? ins.suggestions : undefined
    readonly property bool working: { void App.rev; return Facts.isWorking(appId) }
    readonly property var shown: list ? (working ? list.filter(x => x.status !== "new") : list) : []
    readonly property int spare: list ? list.length - shown.length : 0
    spacing: Kirigami.Units.gridUnit

    Card { visible: tab.list === undefined; QQC2.BusyIndicator { running: visible } }

    Card {
        visible: !!tab.list && tab.list.length === 0
        title: "Nothing to fix right now"
        Para { muted: true; say: "CachyPlay found no crashes or problems for this game." }
    }

    AppliedCard { d: tab.d; ins: tab.ins }

    Card {
        visible: !!tab.list && tab.list.length > 0 && tab.working
        title: "Nothing to fix right now"
        Para { muted: true; say: tab.s.name + " works." + (tab.spare ? " " + tab.spare + " other " + (tab.spare === 1 ? "idea is" : "ideas are") + " kept in case it breaks again." : "") }
        WhyNote {
            visible: tab.spare > 0
            summary: "Show them anyway"
            body: tab.list ? tab.list.filter(x => x.status === "new").map(x => "• " + x.title).join("\n") : ""
        }
    }

    // Find the cause: one change per start, each result recorded.
    Card {
        id: findCause
        readonly property var fc: tab.ins ? tab.ins.find_cause : null
        visible: !tab.working && !!fc && fc.steps.length > 0
        title: "Find the cause"
        Para { say: findCause.fc ? findCause.fc.summary : "" }
        Repeater {
            model: App.keep(parent, "FixesTab.qml:51", findCause.fc ? findCause.fc.steps : [])
            RowLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                Pill {
                    visible: Words.stepLabel[modelData.status] !== ""
                    text: Words.stepLabel[modelData.status]
                    strong: true
                    tint: modelData.status === "ruled_out" ? Colors.muted : modelData.status === "helped" ? Colors.good
                        : modelData.status === "testing" ? Colors.warn : Colors.accent
                }
                Para { say: modelData.title; muted: modelData.status === "ruled_out"; font.strikeout: modelData.status === "ruled_out" }
            }
        }
        Para { muted: true; small: true; say: "One change per start. Each result is recorded, and anything that crashes anyway is crossed off, including things you try in Steam's launch options." }
    }

    Para {
        visible: !tab.working && tab.shown.length > 0
        muted: true
        say: "Worked out on your PC from crashes, logs and how your other games run, most likely first. Every fix can be undone. Labels: Likely (two or more clues agree), Possible (one clue), Long shot (a general fix)."
    }

    Repeater {
        model: App.keep(parent, "FixesTab.qml:76", tab.shown)
        SuggestionCard {
            required property var modelData
            required property int index
            appId: tab.appId
            ins: tab.ins
            sug: modelData
            number: index + 1
            lead: index === 0 && modelData.status === "new"
        }
    }

    // What other players found, counted from their reports; where each stands on this PC.
    Card {
        id: players
        readonly property var found: tab.ins ? tab.ins.players || [] : []
        visible: found.length > 0
        title: "What other players found"
        Repeater {
            model: App.keep(parent, "FixesTab.qml:players", players.found)
            ColumnLayout {
                required property var modelData
                Layout.fillWidth: true
                spacing: 0
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.largeSpacing
                    Para { say: modelData.title; strong: true }
                    Pill {
                        visible: modelData.state !== ""
                        text: Words.capitalise(modelData.state)
                        tint: ["ran well here", "works here"].indexOf(modelData.state) >= 0 ? Colors.good
                            : ["ruled out here", "crashed here"].indexOf(modelData.state) >= 0 ? Colors.bad : Colors.muted
                    }
                }
                Para { visible: modelData.text !== ""; say: modelData.text }
                Para { muted: true; small: true; say: modelData.counted }
            }
        }
        Para { muted: true; small: true; say: "From ProtonDB reports up to " + (tab.ins ? tab.ins.players_read_up_to : "") + ", shipped with CachyPlay: nothing is looked up online. What happens on this PC counts for more." }
    }

    RuledOutCard { visible: !tab.working && names.length > 0; ins: tab.ins }

    // This game next to games that run fine on the same PC.
    CompareCard {
        visible: !!tab.ins && !!tab.ins.summary && Facts.needsAction(tab.ins) && !!tab.ins.working && tab.ins.working.length > 0 && tab.ins.summary.light === "red"
        ins: tab.ins
    }
}
