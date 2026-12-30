// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// "How did it end?" inside the main window: from a game's page, or when a game closes while
// CachyPlay is the window in use.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 28, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 560)
    modal: true
    padding: Kirigami.Units.gridUnit
    property alias step: question.step
    function openFor(q) { question.fresh(q); open() }
    onClosed: App.call("question_done").catch(() => {})
    contentItem: EndQuestion { id: question; onFinished: dlg.close() }
}
