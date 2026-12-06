// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// What's new in this version, from the changelog built into the app.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 36, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 600)
    height: Math.min(Kirigami.Units.gridUnit * 34, parent ? parent.height - Kirigami.Units.gridUnit * 2 : 600)
    modal: true
    padding: Kirigami.Units.gridUnit
    property string notes: ""
    function openNotes() {
        try { notes = App.now("whats_new") } catch (e) { notes = String(e) }
        open()
    }
    contentItem: ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Heading { text: "What's new in " + (App.info.version || "CachyPlay"); level: 2 }
        QQC2.ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            contentWidth: availableWidth
            NotesView { width: parent.width; markdown: dlg.notes }
        }
        RowLayout {
            CButton { icon.name: "help-hint"; text: "Show the tour"; run: () => { dlg.close(); App.ui.startTour() } }
            Item { Layout.fillWidth: true }
            CButton { kind: "primary"; text: "Close"; run: () => dlg.close() }
        }
    }
}
