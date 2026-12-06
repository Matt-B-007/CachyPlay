// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Uninstall: every game is put back first, then CachyPlay is removed.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 30, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 600)
    modal: true
    padding: Kirigami.Units.gridUnit
    property string outcome: ""
    property bool working: false
    onClosed: if (outcome) { App.ui.closeSettings(); App.load() }

    function openFresh() {
        outcome = ""
        working = false
        delSettings.checked = false
        delBackups.checked = false
        keep.checked = true
        open()
        cancel.forceActiveFocus()
    }

    contentItem: ColumnLayout {
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Heading { text: dlg.outcome ? "CachyPlay is uninstalled. Thanks for trying it." : "Uninstall CachyPlay?"; level: 2; wrapMode: Text.Wrap; Layout.fillWidth: true }
        Para { visible: !!dlg.outcome; say: dlg.outcome }
        ColumnLayout {
            visible: !dlg.outcome
            Layout.fillWidth: true
            Para { say: "Every game CachyPlay changed is put back first, then CachyPlay's programs, menu entry and icon are removed. Your games, saves, Steam and the bug reports on your Desktop are not touched." }
            QQC2.CheckBox { id: delSettings; text: "Also delete my settings and logs" }
            QQC2.CheckBox { id: keep; text: "Keep the settings that made my games work (written into Steam's launch options)"; checked: true }
            QQC2.CheckBox { id: delBackups; text: "Also delete save and settings backups" }
        }
        RowLayout {
            Layout.fillWidth: true
            Item { Layout.fillWidth: true }
            CButton { id: cancel; visible: !dlg.outcome; text: "Cancel"; run: () => dlg.close() }
            CButton {
                visible: !dlg.outcome
                kind: "danger"
                enabled: !dlg.working
                text: dlg.working ? "Uninstalling…" : "Uninstall"
                run: () => {
                    dlg.working = true
                    App.call("uninstall", { remove_backups: delBackups.checked, keep_settings: keep.checked, delete_settings: delSettings.checked })
                        .then(m => { dlg.outcome = m }, e => { dlg.working = false; App.toast("Couldn't uninstall: " + e, "error") })
                }
            }
            CButton { visible: !!dlg.outcome; kind: "primary"; text: "Close"; run: () => dlg.close() }
        }
    }
}
