// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// This PC at a glance: graphics, system, the PC check and CachyPlay itself.
GridLayout {
    id: cards
    columns: (parent ? parent.width : width) > Kirigami.Units.gridUnit * 44 ? 4 : 2
    columnSpacing: Kirigami.Units.largeSpacing
    rowSpacing: Kirigami.Units.largeSpacing
    readonly property var o: { void App.rev; return App.overview || {} }
    readonly property var sys: o.system || {}
    readonly property var checks: App.pcCheck || []
    readonly property int bad: checks.filter(c => c.level === "bad").length
    readonly property int warn: checks.filter(c => c.level === "warn").length
    readonly property var u: App.update
    // Like the notice: games that work again don't count.
    readonly property var crashing: {
        const fixed = {}
        for (const g of (o.games || [])) if (g.light === "green") fixed[g.name] = true
        return o.system_crashes ? o.system_crashes.programs.filter(n => !fixed[n]) : []
    }
    readonly property int nowFine: o.system_crashes ? o.system_crashes.programs.length - crashing.length : 0
    readonly property var items: [
        // Not knowing the card isn't the same as having none: say CachyPlay couldn't read it.
        { title: "Graphics", value: sys.driver || sys.gpu || "Couldn't read the card",
          detail: crashing.length >= 2 ? "Driver crashes in " + crashing.length + " games" + (nowFine ? ", not counting " + nowFine + " that " + (nowFine === 1 ? "works" : "work") + " again" : "")
                : (sys.driver && sys.gpu ? sys.gpu : !(sys.driver || sys.gpu) ? "See the PC check" : "No driver crashes across games"),
          tint: crashing.length >= 2 ? "warn" : "" },
        { title: "System", value: sys.distro || "Unknown", detail: sys.kernel ? "Kernel " + sys.kernel : "", tint: "" },
        { title: "PC check", value: !App.pcCheck ? "Checking…" : bad ? Words.plural(bad, "problem") : warn ? warn + " to look at" : "All good",
          detail: "Graphics, Vulkan, Steam and limits", tint: bad ? "bad" : warn ? "warn" : "good", run: () => App.ui.openSettings("pc") },
        { title: "CachyPlay", value: o.version ? "v" + o.version : "", detail: Words.updateWords(u),
          tint: u && u.available && u.latest ? "info" : "", run: u && u.available && u.latest ? () => App.ui.openUpdateDialog({}) : null }
    ]
    Repeater {
        model: App.keep(parent, "SystemCards.qml:39", cards.items)
        Card {
            required property var modelData
            Layout.fillWidth: true
            Layout.fillHeight: true
            edge: modelData.tint ? Colors.level(modelData.tint) : Colors.cardEdge
            spacing: Kirigami.Units.smallSpacing
            QQC2.Label { text: modelData.title; color: Colors.muted; font.pointSize: Kirigami.Theme.smallFont.pointSize }
            // Up to two lines each, in a fixed two-line space: a card's height never depends on
            // its width, so the grid sizes in one go (wrapping text made it go round in circles).
            Para {
                id: valueText
                say: modelData.value
                strong: true
                maximumLineCount: 2
                elide: Text.ElideRight
                Layout.preferredHeight: Math.ceil(valueLines.height * 2)
                FontMetrics { id: valueLines; font: valueText.font }
            }
            Para {
                id: detailText
                say: modelData.detail
                muted: true
                small: true
                maximumLineCount: 2
                elide: Text.ElideRight
                Layout.preferredHeight: Math.ceil(detailLines.height * 2)
                FontMetrics { id: detailLines; font: detailText.font }
            }
            NavLink { visible: !!modelData.run; text: "Details"; run: modelData.run }
        }
    }
}
