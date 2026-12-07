// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Gamescope (render smaller and upscale, frame limit, HDR) and Proton's upscalers, per game.
// Each change is saved at once and used from the next start.
Card {
    id: card
    property var d: null
    readonly property var info: d.display
    readonly property var cur: {
        const c = Object.assign({}, info.settings)
        if (!c.render_percent) c.render_percent = 100
        return c
    }
    readonly property int sw: info.screen ? info.screen[0] : 0
    readonly property int sh: info.screen ? info.screen[1] : 0
    readonly property bool unused: !d.summary.enabled && !info.settings.gamescope && !info.settings.proton_fsr && !info.settings.dlss_upgrade && !info.settings.fsr4_upgrade
    function at(pct) { return sw ? Math.round(sw * pct / 100) + "×" + Math.round(sh * pct / 100) : pct + "%" }
    function save(change) { App.setDisplay(d.summary.app_id, Object.assign({}, cur, change)) }

    component Choice: RowLayout {
        id: choice
        property string label: ""
        property string key: ""
        property var value
        property var options: []
        Layout.fillWidth: true
        QQC2.Label { text: choice.label; Layout.preferredWidth: Math.max(Kirigami.Units.gridUnit * 8, implicitWidth) }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            spacing: Kirigami.Units.smallSpacing
            Repeater {
                model: choice.options
                // The chosen option is filled orange. Not a toggle button: clicking one would flip it
                // on its own and then stop following what's saved.
                CButton {
                    required property var modelData
                    readonly property bool chosen: choice.value === modelData[0]
                    text: modelData[1]
                    kind: chosen ? "primary" : ""
                    Accessible.role: Accessible.RadioButton
                    Accessible.checked: chosen
                    run: () => { const c = {}; c[choice.key] = modelData[0]; card.save(c) }
                }
            }
        }
    }
    component Check: QQC2.CheckBox {
        property string key: ""
        property string help: ""
        Layout.fillWidth: true
        checked: !!card.cur[key]
        onToggled: { const c = {}; c[key] = checked; card.save(c) }
        contentItem: ColumnLayout {
            spacing: 0
            Para { say: parent.parent.text; strong: true }
            Para { say: parent.parent.help; muted: true; small: true }
        }
    }

    RowLayout {
        Layout.fillWidth: true
        ColumnLayout {
            Layout.fillWidth: true
            Kirigami.Heading { text: "Gamescope and upscaling"; level: 3 }
            Para { muted: true; say: "Gamescope runs the game in its own window: it can draw the game smaller and upscale it, cap the frame rate, and turn on HDR. Same as gamescope -- %command% in Steam." }
        }
        QQC2.Switch {
            checked: !!card.cur.gamescope
            Accessible.name: "Gamescope for " + card.d.summary.name
            onToggled: card.save({ gamescope: checked })
        }
    }
    ColumnLayout {
        visible: !!card.cur.gamescope
        Layout.fillWidth: true
        Choice {
            label: "Game draws at"; key: "render_percent"; value: card.cur.render_percent
            options: [[100, card.sw ? card.sw + "×" + card.sh + " (screen)" : "Screen size"], [77, card.at(77)], [67, card.at(67)], [50, card.at(50)]]
        }
        Choice {
            visible: card.cur.render_percent < 100
            label: "Upscaled with"; key: "upscale"; value: card.cur.upscale || "fsr"
            options: [["fsr", "FSR"], ["nis", "NIS"], ["integer", "Sharp pixels"], ["linear", "Smooth"]]
        }
        Choice {
            label: "Frame limit"; key: "fps_limit"; value: card.cur.fps_limit || 0
            options: [[0, "None"], [60, "60"], [120, "120"], [144, "144"]]
        }
        Check { key: "hdr"; text: "HDR"; help: "For HDR screens with HDR turned on in your desktop's display settings." }
        Check { key: "fullscreen"; text: "Fullscreen"; help: "Instead of a window." }
    }
    Para { visible: !!card.info.summary; say: card.info.summary || "" }
    InstallNote {
        visible: !!card.cur.gamescope && !card.info.gamescope_installed
        what: "gamescope isn't installed yet, so the game starts without it. Install it once in a terminal:"
        command: card.info.install_command || ""
    }
    Kirigami.Heading { text: "Upscaling through Proton"; level: 4 }
    Check { key: "proton_fsr"; text: "FSR for games without their own upscaler"; help: "Set a lower resolution in the game, in fullscreen. Needs GE-Proton or proton-cachyos." }
    Check { key: "dlss_upgrade"; text: "Newest DLSS"; help: "NVIDIA cards: Proton swaps the game's DLSS for the newest version." }
    Check { key: "fsr4_upgrade"; text: "FSR 4"; help: "AMD Radeon RX 9000: Proton swaps the game's FSR 3.1 for FSR 4." }
    Para { visible: card.unused; color: Colors.warn; say: "CachyPlay is off for this game, so these aren't used until it's on." }
}
