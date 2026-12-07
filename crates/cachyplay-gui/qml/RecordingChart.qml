// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Frame time over the whole start: spikes in their cause's colour, freezes marked, and the GPU
// clock as a faint line on the same time axis.
ColumnLayout {
    id: chart
    property var r: ({})
    readonly property var causes: {
        const seen = {}
        return (r.spikes || []).map(s => s.cause).filter(c => { if (seen[c]) return false; seen[c] = true; return true })
    }
    Layout.fillWidth: true
    spacing: Kirigami.Units.smallSpacing
    Para {
        say: "Frame time, lower is smoother. Usual frame: " + (chart.r.usual_ms || 0).toFixed(1) + " ms. A spike is over " + Math.round(chart.r.threshold_ms || 0) + " ms."
        muted: true
        small: true
    }
    Flow {
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.largeSpacing
        Repeater {
            model: App.keep(parent, "RecordingChart.qml:28", chart.causes)
            RowLayout {
                required property var modelData
                Rectangle { implicitWidth: 10; implicitHeight: 10; radius: 2; color: Colors.cause(modelData) }
                QQC2.Label { text: Words.cause[modelData]; font.pointSize: Kirigami.Theme.smallFont.pointSize }
            }
        }
        RowLayout {
            visible: (chart.r.freezes || 0) > 0
            Rectangle { implicitWidth: 10; implicitHeight: 10; radius: 5; color: "transparent"; border.color: Colors.bad; border.width: 2 }
            QQC2.Label { text: "Noticeable freeze"; font.pointSize: Kirigami.Theme.smallFont.pointSize }
        }
    }
    Canvas {
        id: canvas
        Layout.fillWidth: true
        Layout.preferredHeight: width * 200 / 900
        Accessible.name: "Frame time over " + Math.round((chart.r.secs || 0) / 60) + " minutes with " + (chart.r.spikes || []).length + " spikes."
        onWidthChanged: requestPaint()
        Component.onCompleted: requestPaint()
        Connections { target: Colors; function onDarkChanged() { canvas.requestPaint() } }
        onPaint: {
            const r = chart.r
            const ctx = getContext("2d")
            ctx.reset()
            if (!r || !r.chart) return
            const k = width / 900
            ctx.scale(k, k)
            const X0 = 40, X1 = 890, BASE = 175, TOP = 30
            const cap = Math.max(r.threshold_ms * 3, 40)
            const x = t => X0 + (t / Math.max(r.secs, 1)) * (X1 - X0)
            const y = ms => BASE - (Math.min(ms, cap) / cap) * (BASE - TOP)
            const n = r.chart.length
            ctx.lineWidth = 1
            // The spike line.
            ctx.strokeStyle = Colors.muted
            ctx.setLineDash([4, 4])
            ctx.beginPath(); ctx.moveTo(X0, y(r.threshold_ms)); ctx.lineTo(X1, y(r.threshold_ms)); ctx.stroke()
            ctx.setLineDash([])
            // Frame times.
            ctx.strokeStyle = Colors.text
            ctx.lineWidth = 1.5
            ctx.beginPath()
            r.chart.forEach((ms, i) => {
                const px = X0 + (i / Math.max(n - 1, 1)) * (X1 - X0)
                const py = y(Math.min(ms, r.threshold_ms * 0.95))
                if (i) ctx.lineTo(px, py); else ctx.moveTo(px, py)
            })
            ctx.stroke()
            // The GPU clock, faint, along the top.
            if (r.clock && r.clock.length && r.clock_usual) {
                const lo = Math.min.apply(null, r.clock.filter(c => c > 0).concat([r.clock_usual])) * 0.95
                const cy = c => 22 - ((c - lo) / Math.max(r.clock_usual - lo, 1)) * 14
                ctx.strokeStyle = Colors.muted
                ctx.lineWidth = 1
                ctx.beginPath()
                r.clock.forEach((c, i) => {
                    const px = X0 + (i / Math.max(r.clock.length - 1, 1)) * (X1 - X0)
                    if (i) ctx.lineTo(px, cy(c || r.clock_usual)); else ctx.moveTo(px, cy(c || r.clock_usual))
                })
                ctx.stroke()
                ctx.fillStyle = Colors.muted
                ctx.font = "11px sans-serif"
                ctx.textAlign = "right"
                ctx.fillText("GPU clock", X1, 12)
            }
            // Spikes, in their cause's colour; freezes get a ring at the top.
            ctx.lineWidth = 2
            for (const s of r.spikes) {
                ctx.strokeStyle = Colors.cause(s.cause)
                ctx.beginPath(); ctx.moveTo(x(s.at), y(r.usual_ms)); ctx.lineTo(x(s.at), y(s.ms)); ctx.stroke()
                if (s.ms >= 100) {
                    ctx.strokeStyle = Colors.bad
                    ctx.beginPath(); ctx.arc(x(s.at), y(cap) - 5, 4, 0, 2 * Math.PI); ctx.stroke()
                }
            }
            // The time axis.
            ctx.strokeStyle = Colors.cardEdge
            ctx.lineWidth = 1
            ctx.beginPath(); ctx.moveTo(X0, BASE); ctx.lineTo(X1, BASE); ctx.stroke()
            ctx.fillStyle = Colors.muted
            ctx.font = "11px sans-serif"
            ctx.textAlign = "left"; ctx.fillText("0 min", X0, 194)
            ctx.textAlign = "center"; ctx.fillText(Math.round(r.secs / 120) + " min", (X0 + X1) / 2, 194)
            ctx.textAlign = "right"; ctx.fillText(Math.round(r.secs / 60) + " min", X1, 194)
        }
    }
}
