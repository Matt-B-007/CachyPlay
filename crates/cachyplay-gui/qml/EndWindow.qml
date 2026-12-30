// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import org.kde.kirigami as Kirigami

// "How did it end?" in a small window of its own, when a game closes and CachyPlay is behind other
// windows or in the tray. It never opens over a game (watch.rs checks), and goes away by itself when
// one starts. Not answered, the question stays on the game's page.
Window {
    id: small
    title: "How did it end? – CachyPlay"
    flags: Qt.Dialog
    // On its own: otherwise it could only show while the main window does.
    transientParent: null
    width: Kirigami.Units.gridUnit * 28
    height: Math.ceil(question.implicitHeight + Kirigami.Units.gridUnit * 2)
    minimumWidth: Kirigami.Units.gridUnit * 20
    minimumHeight: Kirigami.Units.gridUnit * 10
    visible: false
    color: Colors.window
    property alias question: question

    function openFor(q) {
        question.fresh(q)
        question.armed = false
        arm.restart()
        show()
        raise()
        requestActivate()
    }
    function pad(button) { question.pad(button) }
    // Hidden, not closed: closing the last window on screen would quit CachyPlay in the tray.
    function leave() { hide(); App.call("question_done").catch(() => {}) }
    onClosing: close => { close.accepted = false; leave() }

    Timer { id: arm; interval: 700; onTriggered: question.armed = true }
    Shortcut { sequence: "Esc"; onActivated: small.leave() }
    EndQuestion {
        id: question
        x: Kirigami.Units.gridUnit
        y: Kirigami.Units.gridUnit
        width: small.width - 2 * x
        onFinished: small.leave()
    }
}
