// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// One recording: the verdict, the chart, and what caused the spikes with what to do about each.
// Older recordings fold to one line.
Card {
    id: card
    property string appId: ""
    property var ins: null
    property var rec: ({})
    property bool older: false
    property bool open: !older
    readonly property var r: rec.recording || ({})
    readonly property var cap: ins ? (ins.suggestions || []).find(x => x.id === "frame_cap") : null
    readonly property var capped: ins ? (ins.applied || []).find(a => a.id === "frame_cap") : null

    RowLayout {
        Layout.fillWidth: true
        QQC2.AbstractButton {
            Layout.fillWidth: true
            enabled: card.older
            onClicked: card.open = !card.open
            Accessible.name: card.rec.when
            contentItem: RowLayout {
                Kirigami.Icon {
                    visible: card.older
                    source: card.open ? "arrow-down" : "arrow-right"
                    implicitWidth: Kirigami.Units.iconSizes.small
                    implicitHeight: implicitWidth
                }
                Kirigami.Heading { text: card.rec.when || ""; level: 3 }
                Para {
                    muted: true
                    say: card.older && !card.open ? card.rec.verdict : "Played " + Words.duration(card.rec.played_secs || 0)
                }
            }
        }
        CButton { text: "Add to a bug report"; run: () => App.ui.openReport({ appId: card.appId }) }
    }
    ColumnLayout {
        visible: card.open
        Layout.fillWidth: true
        spacing: Kirigami.Units.largeSpacing
        Para { visible: !card.older; strong: true; say: card.rec.verdict || "" }
        Para { muted: true; say: Math.round(card.r.avg_fps || 0) + " FPS on average. " + (card.rec.numbers || "") + (card.r.loading ? " Loading screens are left out." : "") }
        RecordingChart { r: card.r }
        Para { visible: (card.r.findings || []).length === 0; muted: true; say: "No lag spikes in this start." }
        Kirigami.Heading { visible: (card.r.findings || []).length > 0; text: "What caused them"; level: 4 }
        Para { visible: (card.r.findings || []).length > 1; muted: true; small: true; say: "Biggest effect on the slowest moments first." }
        Repeater {
            model: App.keep(parent, "RecordingCard.qml:55", card.r.findings || [])
            RowLayout {
                required property var modelData
                readonly property var f: modelData
                Layout.fillWidth: true
                spacing: Kirigami.Units.largeSpacing
                Rectangle { implicitWidth: 14; implicitHeight: 14; radius: 3; color: Colors.cause(f.cause); Layout.alignment: Qt.AlignTop }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Kirigami.Units.smallSpacing
                    RowLayout {
                        QQC2.Label { text: Words.cause[f.cause]; font.weight: Font.DemiBold }
                        Pill { visible: !!f.confidence; text: f.confidence === "likely" ? "Likely" : "Possible" }
                        QQC2.Label { text: Words.plural(f.count, "hitch", "hitches"); color: Colors.muted }
                    }
                    Para { muted: true; say: f.evidence }
                    // What to do about it.
                    RowLayout {
                        visible: f.cause === "heat" && !!card.capped
                        Layout.fillWidth: true
                        Para { say: card.capped ? card.capped.label + " since " + card.capped.since.replace(/^(Today|Yesterday)/, m => m.toLowerCase()) + ". A little under what it averages keeps the GPU cooler." : "" }
                        CButton { text: "Undo on Fixes"; run: () => { App.tab = "fixes"; App.touch() } }
                    }
                    RowLayout {
                        visible: f.cause === "heat" && !card.capped && !!card.cap && !!card.cap.fix
                        Layout.fillWidth: true
                        Para { muted: true; say: card.cap && card.cap.why ? card.cap.why[card.cap.why.length - 1] : "" }
                        CButton {
                            kind: "primary"
                            text: card.cap ? card.cap.title.replace(/^Cap the frame rate at/, "Cap at") : ""
                            run: () => App.applyFix(card.appId, card.cap.id)
                        }
                    }
                    Para {
                        visible: f.cause !== "unknown" && !(f.cause === "heat" && (card.capped || (card.cap && card.cap.fix)))
                        muted: f.cause !== "shaders"
                        say: f.cause === "heat" ? "Check the case airflow and the GPU fan curve."
                           : f.cause === "shaders" ? "Nothing to do. This fades over the next 2 to 3 starts as the shader cache fills."
                           : f.cause === "memory" ? "Close other programs while playing, or lower the texture quality in the game's settings."
                           : f.cause === "timer" ? "Look for programs that wake up regularly: sync tools, update checkers, RGB or monitoring software." : ""
                    }
                }
            }
        }
    }
}
