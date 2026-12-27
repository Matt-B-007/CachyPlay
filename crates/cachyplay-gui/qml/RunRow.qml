// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// One line in History: a start (open it for its details, and say what happened) or a change.
ColumnLayout {
    id: row
    property var entry: ({})
    property var d: null
    property var ins: null
    property var items: []
    readonly property bool isRun: entry.kind === "run"
    readonly property bool open: { void App.rev; return !!App.openRuns[entry.start] }
    readonly property var newestEnded: items.find(x => x.kind === "run" && !x.running)
    readonly property bool ask: isRun && !entry.running
        && ((entry === newestEnded && !(entry.note && entry.note.kind)) || (!!ins && !!ins.progress && ins.progress.ask_online === entry.start))
    readonly property color tint: ({ crash: Colors.bad, problem: Colors.bad, didnt_start: Colors.bad, short: Colors.warn, running: Colors.warn, fine: Colors.good })[entry.outcome] || Colors.muted
    readonly property var chips: {
        if (!isRun) return []
        const r = entry
        const out = []
        if (r.tool) out.push([r.tool, ""])
        if (r.graphics) out.push([r.graphics, ""])
        out.push(r.through_cachyplay
            ? [(r.applied.length ? "With: " + r.applied.map(a => a.replace(/^Fix: /, "").split(":")[0]).join(", ") : "CachyPlay on"), ""]
            : ["CachyPlay off", "muted"])
        if (r.steam_options && r.steam_options.length) out.push(["Steam: " + r.steam_options.join(" "), ""])
        if (r.gpu) out.push(["On " + r.gpu.replace(/^the /, ""), r.gpu_integrated ? "warn" : ""])
        if (r.counts) out.push([r.counts, r.counts.startsWith("✓") ? "good" : "muted"])
        if (r.note && r.note.said) out.push(["You wrote a note", ""])
        if (r.note && r.note.kind) {
            const c = Words.noteChoices.find(x => x[0] === r.note.kind)
            out.push([(c ? c[1] : r.note.kind) + (r.note.online === true ? " · online" : r.note.online === false ? " · offline" : ""), ""])
        }
        return out
    }
    Layout.fillWidth: true
    spacing: Kirigami.Units.smallSpacing

    Kirigami.Separator { Layout.fillWidth: true }

    // A change (fix, Proton switch, update): one line.
    RowLayout {
        visible: !row.isRun
        Layout.fillWidth: true
        WhenLabel { text: Words.when(row.entry.at) }
        Para { say: row.entry.text || ""; muted: row.entry.what !== "mine" }
        CButton {
            visible: row.entry.what === "mine"
            flat: true
            icon.name: "edit-delete"
            text: "Remove"
            run: () => App.removeMyChange(row.d.summary.app_id, row.entry.at)
        }
    }

    // A start.
    QQC2.ItemDelegate {
        visible: row.isRun
        Layout.fillWidth: true
        Accessible.name: Words.when(row.entry.start) + ": " + row.entry.text
        onClicked: { if (row.open) delete App.openRuns[row.entry.start]; else App.openRuns[row.entry.start] = true; App.touch() }
        contentItem: RowLayout {
            Kirigami.Icon { source: row.open ? "arrow-down" : "arrow-right"; implicitWidth: Kirigami.Units.iconSizes.small; implicitHeight: implicitWidth }
            WhenLabel { text: Words.when(row.entry.start) }
            Para { say: row.entry.text || ""; color: row.tint; strong: true }
        }
    }
    Flow {
        visible: row.isRun
        Layout.fillWidth: true
        Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
        spacing: Kirigami.Units.smallSpacing
        Repeater {
            model: App.keep(parent, "RunRow.qml:69", row.chips)
            Pill {
                required property var modelData
                text: modelData[0]
                tint: modelData[1] === "warn" ? Colors.warn : modelData[1] === "good" ? Colors.good : Colors.muted
            }
        }
    }
    ColumnLayout {
        visible: row.isRun && row.open
        Layout.fillWidth: true
        Para { visible: !!row.entry.crash_detail; say: row.entry.crash_detail || "" }
        Para { visible: !!row.entry.card; say: row.entry.card || "" }
        Para { visible: !!row.entry.in_game; muted: true; say: "In-game settings: " + (row.entry.in_game || "") }
        Para {
            muted: true
            say: !row.isRun ? "" : [
                row.entry.secs !== null && row.entry.secs !== undefined ? "Ran " + Words.duration(row.entry.secs) : null,
                row.entry.exit_code !== null && row.entry.exit_code !== undefined ? "exit code " + row.entry.exit_code : null,
                (row.entry.applied || []).length ? "CachyPlay applied: " + row.entry.applied.join("; ") : null,
                row.entry.kernel ? "kernel " + row.entry.kernel : null
            ].filter(Boolean).join(" · ")
        }
        // What you saw, in your words: it goes into bug reports next to this start.
        QQC2.Label { text: "What did you see? (optional, goes into bug reports)"; color: Colors.muted }
        QQC2.TextField {
            id: said
            Layout.fillWidth: true
            maximumLength: 500
            placeholderText: "For example: picture froze when the match loaded, sound kept going"
            readonly property string stored: row.entry.note ? row.entry.note.said || "" : ""
            text: stored
            onEditingFinished: if (text.trim() !== stored) App.setRunSaid(row.d.summary.app_id, row.entry.start, text)
            Accessible.name: "What did you see in this start"
        }
    }

    // What happened? (and online or offline, when only online starts count)
    ColumnLayout {
        visible: row.ask
        Layout.fillWidth: true
        readonly property string kind: row.entry.note ? row.entry.note.kind || "" : ""
        Para { visible: !parent.kind; muted: true; say: "What happened?" }
        Flow {
            visible: !parent.kind
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            Repeater {
                model: Words.noteChoices
                CButton { required property var modelData; text: modelData[1]; run: () => App.setRunNote(row.d.summary.app_id, row.entry.start, modelData[0], null) }
            }
        }
        Flow {
            visible: !(row.entry.note && row.entry.note.online !== null && row.entry.note.online !== undefined)
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            QQC2.Label {
                text: row.ins && row.ins.progress && row.ins.progress.online_only ? "Was that online? (only online starts count)" : "Online or offline?"
                color: Colors.muted
            }
            CButton { text: "Online"; run: () => App.setRunNote(row.d.summary.app_id, row.entry.start, "", true) }
            CButton { text: "Offline"; run: () => App.setRunNote(row.d.summary.app_id, row.entry.start, "", false) }
        }
    }
}
