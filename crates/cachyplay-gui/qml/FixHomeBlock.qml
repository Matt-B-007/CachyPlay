// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Where a working fix lives: added by CachyPlay, in Steam's launch options, or both.
ColumnLayout {
    id: block
    property var d: null
    property var home: ({})
    Layout.fillWidth: true
    spacing: Kirigami.Units.smallSpacing
    QQC2.Label { text: "Where the fix lives"; color: Colors.muted; font.weight: Font.DemiBold }
    Repeater {
        model: [["Added by CachyPlay", !!block.home.by_cachyplay, "Now", block.d && block.d.summary.enabled ? "Not for this fix" : "Off"],
                ["In your Steam launch options", !!block.home.in_steam, "Now", "Not yet"]]
        RowLayout {
            required property var modelData
            Layout.fillWidth: true
            QQC2.Label { text: modelData[0]; Layout.fillWidth: true }
            StatusLine { light: modelData[1] ? "green" : "grey"; text: modelData[1] ? modelData[2] : modelData[3] }
        }
    }
    Para { visible: !!block.home.typed; muted: true; say: "You typed this there yourself:" }
    CodeText { visible: !!block.home.typed; text: block.home.typed || "" }
}
