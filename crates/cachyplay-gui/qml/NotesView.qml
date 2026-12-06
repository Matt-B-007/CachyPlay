// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// Release notes (markdown from GitHub or the changelog): headings, bullets and paragraphs, with
// `code` shown as code. Everything else is text.
ColumnLayout {
    property string markdown: ""
    spacing: Kirigami.Units.smallSpacing
    Layout.fillWidth: true
    Repeater {
        model: App.keep(parent, "NotesView.qml:15", Words.notesBlocks(parent.markdown))
        QQC2.Label {
            required property var modelData
            Layout.fillWidth: true
            Layout.topMargin: modelData.kind === "head" ? Kirigami.Units.largeSpacing : 0
            Layout.leftMargin: modelData.kind === "bullet" ? Kirigami.Units.gridUnit : 0
            wrapMode: Text.Wrap
            textFormat: Text.StyledText
            text: (modelData.kind === "bullet" ? "• " : "") + Words.codeRich(modelData.text)
            font.weight: modelData.kind === "head" ? Font.DemiBold : Font.Normal
        }
    }
}
