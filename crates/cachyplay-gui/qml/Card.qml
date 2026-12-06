// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// A card: a raised box holding one topic. Children stack top to bottom.
Rectangle {
    id: card
    default property alias content: column.data
    property alias spacing: column.spacing
    property string title: ""
    property bool lead: false
    property color edge: lead ? Colors.accent : Colors.cardEdge
    readonly property int pad: Kirigami.Units.gridUnit
    Layout.fillWidth: true
    implicitWidth: column.implicitWidth + 2 * pad
    implicitHeight: column.implicitHeight + 2 * pad
    radius: Kirigami.Units.cornerRadius
    color: Colors.card
    border.width: 1
    border.color: edge
    ColumnLayout {
        id: column
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: card.pad }
        spacing: Kirigami.Units.largeSpacing
        Kirigami.Heading {
            visible: card.title !== ""
            text: Words.possessives(card.title)
            level: 3
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
    }
}
