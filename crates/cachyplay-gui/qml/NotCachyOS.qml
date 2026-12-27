// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The whole window on a system that isn't CachyOS: what CachyPlay is for and that it changes
// nothing here. It doesn't load the rest of the app (no Steam, no settings, no updates).
QQC2.ApplicationWindow {
    id: win
    title: "CachyPlay"
    width: Kirigami.Units.gridUnit * 34
    height: Kirigami.Units.gridUnit * 18
    minimumWidth: Math.max(Kirigami.Units.gridUnit * 22, buttons.implicitWidth + Kirigami.Units.gridUnit * 4)
    // Always tall enough for the text at the current width, and the button under it.
    minimumHeight: content.y + content.height + Kirigami.Units.gridUnit * 2 + buttons.implicitHeight
                   + Kirigami.Units.gridUnit * 2
    visible: true
    color: Colors.window

    readonly property var info: JSON.parse(Backend.now("app_info", "{}")).data || ({})
    readonly property var system: info.system || ({})

    // A Column, not a layout: wrapped text gets the height it needs at the window's width.
    Column {
        id: content
        x: Kirigami.Units.gridUnit * 2
        y: Kirigami.Units.gridUnit * 2
        width: win.width - Kirigami.Units.gridUnit * 4
        spacing: Kirigami.Units.largeSpacing
        Image {
            source: "qrc:/cachyplay/logo.svg"
            sourceSize.width: Kirigami.Units.iconSizes.large
            sourceSize.height: Kirigami.Units.iconSizes.large
        }
        Kirigami.Heading {
            objectName: "notCachyOSTitle"
            width: parent.width
            level: 1
            text: "CachyPlay is made for CachyOS"
            color: Colors.text
            wrapMode: Text.WordWrap
        }
        QQC2.Label {
            objectName: "notCachyOSText"
            width: parent.width
            text: "This is " + (win.system.name || "another system") + ". CachyPlay doesn't run here and "
                  + "changes nothing: not Steam, not your games. Games set to start through CachyPlay still "
                  + "start, just without its fixes."
            color: Colors.text
            wrapMode: Text.WordWrap
        }
        QQC2.Label {
            width: parent.width
            text: win.said || (win.asking
                ? "This puts every game's launch options back, then removes CachyPlay's programs, menu entry and icon. Your games, saves and settings stay."
                : "Uninstall takes CachyPlay off this PC. In a terminal: cachyplay uninstall")
            color: Colors.muted
            font: Kirigami.Theme.smallFont
            wrapMode: Text.WordWrap
        }
    }
    // Uninstall asks first: the same button does it on the second press, with what it does above it.
    property bool asking: false
    property bool working: false
    property bool gone: false
    property string said: ""
    Connections {
        target: Backend
        function onAnswered(id, ok, data) {
            if (id !== 1 || !win.working) return
            win.working = false
            win.asking = false
            win.gone = ok
            let r = data
            try { r = JSON.parse(data) } catch (e) {}
            win.said = ok ? "CachyPlay is uninstalled. " + r : "Couldn't uninstall: " + r
        }
    }
    Row {
        id: buttons
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: Kirigami.Units.gridUnit * 2
        spacing: Kirigami.Units.smallSpacing
        CButton {
            objectName: "uninstallHere"
            visible: !win.gone
            enabled: !win.working
            kind: win.asking ? "danger" : ""
            text: win.working ? "Uninstalling…" : win.asking ? "Uninstall now" : "Uninstall…"
            run: () => {
                if (!win.asking) { win.said = ""; win.asking = true; return }
                win.working = true
                Backend.call(1, "uninstall", JSON.stringify({ remove_backups: false, keep_settings: false, delete_settings: false }))
            }
        }
        QQC2.Button {
            id: close
            text: win.asking && !win.working ? "Cancel" : "Close"
            onClicked: if (win.asking && !win.working) win.asking = false
                       else Qt.quit()
        }
    }

    // --check-window: this screen at three widths, then close (scripts/check.sh reads the output).
    LayoutCheck { id: layoutCheck; win: win }
    Timer {
        running: !!win.info.window_check
        interval: 800
        onTriggered: layoutCheck.check("not CachyOS", () => {
            if (layoutCheck.problems.length) {
                console.warn("window check: " + layoutCheck.problems.length + " layout problem(s)")
                Qt.exit(4)
            } else {
                console.info("window check: done (not CachyOS)")
                Qt.exit(0)
            }
        })
    }
}
