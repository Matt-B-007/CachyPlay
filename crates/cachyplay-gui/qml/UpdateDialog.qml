// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// "CachyPlay X is available" (+ Beta tag), "You have X", release notes, Update now · Later ·
// Skip this version; then progress and Restart.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 34, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 600)
    height: Math.min(implicitHeight, parent ? parent.height - Kirigami.Units.gridUnit * 2 : 700)
    modal: true
    padding: Kirigami.Units.gridUnit
    property var rel: null
    property bool toStable: false
    property string phase: "ask" // ask, working, done
    readonly property var u: App.update || ({})

    function openFor(o) {
        const u = App.update
        const r = o.toStable ? u && u.stable_now : u && u.latest
        if (!r || (!o.toStable && !u.available)) return
        rel = r
        toStable = !!o.toStable
        phase = "ask"
        open()
    }

    function updateNow() {
        phase = "working"
        App.call("install_update", { to_stable: toStable }).then(function () {
            phase = "done"
            // A new object, so everything showing "Update available" sees the change at once.
            App.update = Object.assign({}, App.update, { available: false, can_roll_back: true })
            App.touch()
        }, function (e) {
            phase = "ask"
            App.toast("The update wasn't installed: " + e + " You still have " + dlg.u.current + ".", "error")
        })
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        RowLayout {
            Kirigami.Heading { text: dlg.rel ? "CachyPlay " + dlg.rel.tag.replace(/^v/, "") + " is available" : ""; level: 2; Layout.fillWidth: true; wrapMode: Text.Wrap }
            Pill { visible: !!dlg.rel && dlg.rel.prerelease; text: Words.versionKind(dlg.rel ? dlg.rel.tag : ""); tint: Colors.warn; strong: true }
        }
        Para {
            say: dlg.u.kind === "package" ? "You have " + dlg.u.current + ". CachyPlay was installed from the AUR, so your package manager updates it:"
               : dlg.u.kind === "notinstalled" ? "You have " + dlg.u.current + ", running from a download or build folder. Install CachyPlay first, then update."
               : "You have " + dlg.u.current + "."
        }
        Para { visible: dlg.toStable; say: "You're on " + Words.versionKind(dlg.u.current).toLowerCase() + " " + dlg.u.current + ". This installs the newest normal version." }
        QQC2.ScrollView {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(notes.implicitHeight, Kirigami.Units.gridUnit * 14)
            contentWidth: availableWidth
            NotesView { id: notes; width: parent.width; markdown: dlg.rel ? dlg.rel.notes || "" : "" }
        }
        RowLayout {
            visible: dlg.u.kind === "package"
            Layout.fillWidth: true
            CodeText { text: dlg.u.command || "" }
            CButton { icon.name: "edit-copy"; text: "Copy"; run: () => App.ui.copyText(dlg.u.command, "Copied. Paste it into a terminal.") }
        }
        ColumnLayout {
            visible: dlg.phase !== "ask"
            Layout.fillWidth: true
            QQC2.ProgressBar { Layout.fillWidth: true; indeterminate: dlg.phase === "working"; value: 1 }
            Para { muted: true; say: dlg.phase === "working" ? "Downloading the update and checking its signature…" : "Update installed. Restart to use it." }
        }
        RowLayout {
            Layout.fillWidth: true
            NavLink { visible: dlg.phase === "ask" && !dlg.toStable; text: "Skip this version"; run: () => { dlg.close(); App.skipVersion(dlg.rel.tag) } }
            Item { Layout.fillWidth: true }
            CButton { visible: dlg.phase !== "working"; text: dlg.phase === "done" ? "Restart later" : "Later"; run: () => dlg.close() }
            CButton {
                visible: dlg.u.kind !== "package"
                kind: "primary"
                enabled: dlg.phase !== "working"
                text: dlg.phase === "done" ? "Restart" : dlg.u.kind === "notinstalled" ? "Install CachyPlay" : "Update now"
                run: () => dlg.phase === "done" ? App.call("restart_app")
                         : dlg.u.kind === "notinstalled" ? (dlg.close(), App.installSelf()) : dlg.updateNow()
            }
        }
    }
}
