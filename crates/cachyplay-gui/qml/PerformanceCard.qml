// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Performance: record a start with MangoHud, then the frame rate, the slowest moments and the
// trend across recordings.
Card {
    id: card
    property var d: null
    property var ins: null
    readonly property var s: d.summary
    readonly property var pv: (ins && ins.performance) || { available: false, mode: "off", recordings: [] }
    readonly property var recs: pv.recordings || []
    readonly property var r: recs.length ? recs[0].recording : null
    readonly property var trend: recs.slice(0, 4).reverse()
    readonly property var cmp: pv.compare || null
    title: "Performance"
    Accessible.name: "Performance"

    // Nothing recorded yet.
    Para {
        visible: !card.r
        strong: true
        say: card.pv.available && card.pv.mode !== "off" ? (card.pv.mode === "every" ? "Recording every start." : "Recording the next start.") : "Not recorded yet."
    }
    Para {
        visible: !card.r && !card.pv.available
        muted: true
        say: "Recording frame times needs MangoHud, which isn't installed. Install it from a terminal, then come back here:"
    }
    CodeText { visible: !card.r && !card.pv.available; text: "sudo pacman -S mangohud" }
    Para {
        visible: !card.r && card.pv.available && card.pv.mode !== "off"
        muted: true
        say: card.s.enabled ? "Play as usual. Nothing shows on screen; the results appear here when you quit."
                            : "Turn CachyPlay on for this game: recording happens when it starts the game."
    }
    ColumnLayout {
        visible: !card.r && card.pv.available && card.pv.mode === "off"
        Layout.fillWidth: true
        Para { muted: true; say: "If the game stutters or feels slow, record one start. You'll see the frame rate, the slowest moments and any lag spikes, with what caused them." }
        Repeater {
            model: [["view-refresh", "Just the next start, then it stops"], ["video-display", "Nothing shown on screen while you play"]]
            // One wrapping line with its icon inside: a row of icon and text doesn't grow taller
            // when the text wraps (Qt's layouts don't follow wrapping), so it would overlap.
            Para {
                required property var modelData
                say: modelData[1]
                muted: true
                leftPadding: Kirigami.Units.iconSizes.small + Kirigami.Units.smallSpacing
                // At least as tall as its icon (a small font's line can be shorter than the icon).
                Layout.minimumHeight: Kirigami.Units.iconSizes.small
                Kirigami.Icon {
                    source: parent.modelData[0]
                    width: Kirigami.Units.iconSizes.small
                    height: width
                    // Centred on the first line.
                    y: Math.max(0, (parent.contentHeight / Math.max(1, parent.lineCount) - height) / 2)
                }
            }
        }
    }
    CButton {
        visible: !card.r && card.pv.available
        kind: card.pv.mode === "off" ? "primary" : ""
        text: card.pv.mode === "off" ? "Record next start" : "Cancel"
        run: () => App.setRecording(card.s.app_id, card.pv.mode === "off" ? "next" : "off")
    }

    // The newest recording.
    Para { visible: !!card.r; strong: true; say: card.recs.length ? card.recs[0].verdict : "" }
    BigNumbers {
        visible: !!card.r
        pairs: card.r ? [[Math.round(card.r.avg_fps) + " FPS", "average"], [Math.round(card.r.low_fps) + " FPS", "slowest 1%"],
                         [String(card.r.hitches + card.r.freezes), (card.r.hitches + card.r.freezes === 1 ? "hitch" : "hitches") + ", " + card.r.freezes + " " + (card.r.freezes === 1 ? "freeze" : "freezes")]] : []
    }

    // The slowest 1% across the last few recordings, with where the newest fix went on.
    ColumnLayout {
        id: trendBox
        visible: !!card.r && card.trend.length > 1
        Layout.fillWidth: true
        spacing: Kirigami.Units.smallSpacing
        readonly property real most: Math.max.apply(null, card.trend.map(x => x.recording.low_fps).concat([1]))
        Para { muted: true; small: true; say: "Slowest 1% of frames, last " + card.trend.length + " recordings (higher is smoother)" }
        RowLayout {
            spacing: Kirigami.Units.largeSpacing
            Accessible.name: card.trend.map(x => x.when + ": " + Math.round(x.recording.low_fps) + " FPS").join(". ")
            Repeater {
                model: App.keep(parent, "PerformanceCard.qml:81", card.trend)
                ColumnLayout {
                    required property var modelData
                    required property int index
                    spacing: 2
                    Layout.alignment: Qt.AlignBottom
                    QQC2.Label { text: String(Math.round(modelData.recording.low_fps)); font.pointSize: Kirigami.Theme.smallFont.pointSize; Layout.alignment: Qt.AlignHCenter }
                    Rectangle {
                        Layout.alignment: Qt.AlignHCenter
                        implicitWidth: Kirigami.Units.gridUnit * 1.6
                        implicitHeight: Math.max(4, Math.round(modelData.recording.low_fps / trendBox.most * Kirigami.Units.gridUnit * 3))
                        radius: 3
                        color: index === card.trend.length - 1 ? Colors.accent : Colors.muted
                    }
                    QQC2.Label { text: modelData.when.split(",")[0]; color: Colors.muted; font.pointSize: Kirigami.Theme.smallFont.pointSize; Layout.alignment: Qt.AlignHCenter }
                }
            }
        }
        Para { visible: !!card.cmp; muted: true; small: true; say: card.cmp ? card.cmp.fix + " went on before the newest recording." : "" }
    }
    Pill {
        visible: !!card.r && !!card.cmp && card.cmp.helped
        tint: Colors.good
        strong: true
        text: card.cmp ? "Better since " + card.cmp.fix.replace(/^Capped at /, "the ").replace(/ FPS$/, " FPS cap") : ""
    }
    RowLayout {
        visible: !!card.r && !!card.pv.stop_hint
        Layout.fillWidth: true
        Para { muted: true; small: true; say: "It's smooth now, so recording every start isn't needed." }
        CButton { text: "Stop recording every start"; run: () => App.setRecording(card.s.app_id, "off") }
    }
    Item { Layout.fillHeight: true }
    RowLayout {
        visible: !!card.r
        Layout.fillWidth: true
        NavLink { text: "See recordings in History"; run: () => { App.tab = "history"; App.touch() } }
        Item { Layout.fillWidth: true }
        QQC2.Label {
            text: card.recs.length ? "Recorded " + card.recs[0].when.replace(/^Today/, "today").replace(/^Yesterday/, "yesterday") : ""
            color: Colors.muted
            font.pointSize: Kirigami.Theme.smallFont.pointSize
        }
    }
}
