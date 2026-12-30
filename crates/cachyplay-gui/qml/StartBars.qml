// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The latest starts, oldest first: one bar each, as tall as it ran long, green or red. While a fix
// is being tested, a dashed line shows how long a clean run is, and empty bars the runs still to
// go. Under each bar: the day and the Proton. A bar opens that start in History. A plain column, so
// it's always exactly as tall as what's in it (a layout inside a card didn't follow the wrapping).
Column {
    id: chart
    property var ins: null
    property string appId: ""
    readonly property var p: ins ? ins.progress : null
    readonly property bool testing: Facts.testingStage(p) && !!p.fix_label
    readonly property int playing: { void App.rev; return Facts.livePlaying(appId) }
    readonly property var runs: Facts.runsOf(ins)
    // The line is only worth drawing once something went wrong or is being tested.
    readonly property bool lined: !!p && (testing || p.stage === "works_with_fix" || runs.some(r => r.outcome === "crash" || r.outcome === "problem"))
    readonly property int needed: p ? p.needed_secs : 0
    // The start going on now is one of the runs still to go, when it counts.
    readonly property int toGo: !testing ? 0 : Math.max(0, 3 - p.clean_runs - (playing >= 0 && p.playing_counts ? 1 : 0))

    readonly property int lineH: Math.ceil(words.height)
    // As many bars as there's room for; the runs still to go always show.
    readonly property int slots: Math.max(toGo + 2, Math.min(8, Math.floor(width / (words.averageCharacterWidth * 11))))
    readonly property var shown: runs.slice(0, slots - toGo).reverse()
    readonly property int bars: shown.length + toGo
    readonly property real slot: bars ? Math.min(width / bars, Kirigami.Units.gridUnit * 9) : 0
    readonly property int gap: Kirigami.Units.largeSpacing
    readonly property int area: Kirigami.Units.gridUnit * 8
    readonly property int headroom: lineH * 2 + 4

    readonly property real longest: Math.max.apply(null, [60].concat(shown.map(r => secsOf(r))))
    // A very long start would press everything else flat: bars stop at two and a half clean runs.
    readonly property real most: lined ? Math.min(Math.max(longest, needed * 1.25), needed * 2.5) : longest
    readonly property bool cut: longest > most
    readonly property var barTint: ({ fine: Colors.good, ok: Colors.muted, crash: Colors.bad, problem: Colors.bad, short: Colors.warn, unsure: Colors.muted, running: Colors.accent })
    spacing: Kirigami.Units.smallSpacing
    visible: bars > 0

    function secsOf(r) { return r.running ? Math.max(0, playing) : r.secs || 0 }
    function high(secs) { return Math.round(Math.min(secs, most) / most * area) }
    // "proton-cachyos-slr (11.0-20261015)" is "proton-cachyos-slr" here; the whole name is in the tip.
    function proton(r) { return String(r.tool || "").replace(/ \(.*\)$/, "") }

    FontMetrics { id: words; font: twin.font }
    QQC2.Label { id: twin; visible: false; font.pointSize: Kirigami.Theme.smallFont.pointSize }

    Item {
        id: plot
        objectName: "startBars"
        width: chart.width
        height: chart.headroom + chart.area + chart.lineH * 3 + Kirigami.Units.smallSpacing * 2
        Accessible.role: Accessible.Grouping
        Accessible.name: "The last " + Words.plural(chart.shown.length, "start") + ", oldest first" + (chart.toGo ? ", then " + Words.plural(chart.toGo, "clean run") + " still to go" : "")

        // The clean-run line, behind the bars.
        Row {
            visible: chart.lined
            y: chart.headroom + chart.area - chart.high(chart.needed)
            spacing: 5
            Repeater {
                model: chart.lined ? Math.floor(chart.slot * chart.bars / 13) : 0
                Rectangle { width: 8; height: 2; color: Colors.muted }
            }
        }
        // The floor the bars stand on.
        Rectangle { y: chart.headroom + chart.area; width: chart.slot * chart.bars; height: 1; color: Colors.muted }

        Repeater {
            model: App.keep(chart, "StartBars.runs", chart.shown)
            QQC2.AbstractButton {
                id: bar
                required property var modelData
                required property int index
                readonly property int tall: Math.max(6, chart.high(chart.secsOf(modelData)))
                readonly property string said: Words.when(modelData.start) + ": " + (modelData.running ? "Playing now, " + Words.duration(chart.secsOf(modelData)) + " so far" : modelData.text)
                    + (modelData.tool ? ", on " + modelData.tool : "") + (modelData.counts ? " (" + modelData.counts + ")" : "")
                x: index * chart.slot
                width: Math.max(4, chart.slot - chart.gap)
                height: plot.height
                focusPolicy: Qt.StrongFocus
                Accessible.name: said
                Accessible.description: "Opens this start in History"
                QQC2.ToolTip.text: said
                QQC2.ToolTip.visible: hovered || visualFocus
                QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
                onClicked: { App.openRuns[modelData.start] = true; App.tab = "history"; App.touch() }
                HoverHandler { cursorShape: Qt.PointingHandCursor }
                background: Item {
                    // How long it ran, on the card's own colour so the line doesn't cross it.
                    Rectangle {
                        anchors.fill: time
                        color: Colors.card
                    }
                    QQC2.Label {
                        id: time
                        anchors { bottom: block.top; bottomMargin: 2 }
                        width: Math.min(implicitWidth, parent.width)
                        text: bar.modelData.running || bar.modelData.secs !== null && bar.modelData.secs !== undefined ? Words.duration(chart.secsOf(bar.modelData)) : "?"
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        color: Colors.text
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                        font.weight: Font.DemiBold
                    }
                    Rectangle {
                        id: block
                        y: chart.headroom + chart.area - height
                        width: parent.width
                        height: bar.tall
                        radius: 3
                        color: chart.barTint[bar.modelData.outcome] || Colors.muted
                        border.width: bar.visualFocus ? 2 : 0
                        border.color: Colors.text
                    }
                    QQC2.Label {
                        id: day
                        y: chart.headroom + chart.area + Kirigami.Units.smallSpacing
                        width: parent.width
                        text: Words.capitalise(Words.shortDay(bar.modelData.start))
                        elide: Text.ElideRight
                        color: Colors.text
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                    }
                    QQC2.Label {
                        anchors.top: day.bottom
                        width: parent.width
                        text: chart.proton(bar.modelData)
                        wrapMode: Text.Wrap
                        maximumLineCount: 2
                        elide: Text.ElideRight
                        color: Colors.muted
                        font.pointSize: Kirigami.Theme.smallFont.pointSize
                    }
                }
            }
        }

        // The runs still to go.
        Repeater {
            model: chart.toGo
            Rectangle {
                required property int index
                x: (chart.shown.length + index) * chart.slot
                y: chart.headroom + chart.area - height
                width: Math.max(4, chart.slot - chart.gap)
                height: chart.high(chart.needed)
                radius: 3
                color: Colors.hover
                border.width: 1
                border.color: Colors.muted
                QQC2.Label {
                    x: Kirigami.Units.smallSpacing
                    y: Kirigami.Units.smallSpacing
                    width: parent.width - 2 * x
                    text: index === 0 ? "Next" : "Then"
                    elide: Text.ElideRight
                    color: Colors.text
                    font.pointSize: Kirigami.Theme.smallFont.pointSize
                    font.weight: Font.DemiBold
                }
            }
        }
    }

    // What the colours and the line mean: one wrapping line, coloured squares in the text.
    QQC2.Label {
        objectName: "startBarsKey"
        width: chart.width
        wrapMode: Text.Wrap
        textFormat: Text.StyledText
        font.pointSize: Kirigami.Theme.smallFont.pointSize
        color: Colors.muted
        text: {
            const has = list => chart.shown.some(r => list.indexOf(r.outcome) >= 0)
            const square = (c, t) => "<font color=\"" + Qt.tint(Colors.card, c) + "\">■</font>&nbsp;" + t
            return [has(["fine"]) ? square(Colors.good, "No&nbsp;crash") : "",
                    has(["crash", "problem"]) ? square(Colors.bad, "Crashed&nbsp;or&nbsp;had&nbsp;a&nbsp;problem") : "",
                    has(["short"]) ? square(Colors.warn, "Closed&nbsp;early") : "",
                    has(["ok", "unsure"]) ? square(Colors.muted, "Not&nbsp;known") : "",
                    has(["running"]) ? square(Colors.accent, "Playing&nbsp;now") : "",
                    chart.lined ? "–&nbsp;–&nbsp;Clean&nbsp;run:&nbsp;" + Words.duration(chart.needed).replace(/ /g, "&nbsp;") : "",
                    chart.cut ? "The&nbsp;longest&nbsp;bars&nbsp;are&nbsp;cut&nbsp;short" : ""]
                .filter(Boolean).join("&nbsp;&nbsp;&nbsp; ")
        }
    }
}
