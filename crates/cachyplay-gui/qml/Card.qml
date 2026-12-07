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
    // Its width comes from where it's placed, never from its words: they wrap to fit. (Letting
    // wrapping text set widths makes Qt's layouts go round in circles, give up, and leave cards
    // too short, so what's below runs into them.) Two cards side by side share the row evenly.
    Layout.preferredWidth: Kirigami.Units.gridUnit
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
