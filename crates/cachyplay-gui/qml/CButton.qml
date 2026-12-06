// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A button. `kind: "primary"` is the one main action, filled orange; `"danger"` removes or undoes
// something for good, filled red. Anything else is a normal Breeze button. (Plasma's own
// "highlighted" style only draws a thin outline, so the fill is drawn here, over the button's
// usual frame, with its own label on top; normal buttons keep the style's label untouched.)
QQC2.Button {
    id: b
    property string kind: ""
    property string tip: ""
    property var run: null
    readonly property bool filled: kind !== ""
    readonly property color fill: kind === "danger" ? Colors.bad : Colors.accent
    readonly property color ink: kind === "danger" ? Colors.onDanger : Colors.accentInk
    // A filled button is as wide as its own label (bold, with the icon), not the style's hidden
    // one, so the words never run past its edges.
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            (filled ? own.implicitWidth : implicitContentWidth) + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             (filled ? own.implicitHeight : implicitContentHeight) + topPadding + bottomPadding)
    onClicked: if (run) run()
    QQC2.ToolTip.text: tip
    QQC2.ToolTip.visible: tip !== "" && hovered
    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
    Accessible.name: text
    Rectangle {
        parent: b.background
        visible: b.filled
        anchors.fill: parent
        radius: Kirigami.Units.cornerRadius
        color: !b.enabled ? Colors.hover : b.down ? Qt.darker(b.fill, 1.15) : b.hovered ? Qt.lighter(b.fill, 1.08) : b.fill
        border.width: b.visualFocus ? 2 : 0
        border.color: Colors.text
    }
    // On a filled button the style's own label is hidden and this one shows, in the fill's ink.
    Binding { target: b.contentItem; property: "opacity"; value: b.filled ? 0 : 1; when: !!b.contentItem }
    Row {
        id: own
        visible: b.filled
        anchors.centerIn: parent
        spacing: Kirigami.Units.smallSpacing
        z: 2
        Kirigami.Icon {
            visible: b.icon.name !== ""
            source: b.icon.name
            color: b.ink
            implicitWidth: Kirigami.Units.iconSizes.small
            implicitHeight: implicitWidth
            anchors.verticalCenter: parent.verticalCenter
        }
        QQC2.Label {
            text: b.text
            color: !b.enabled ? Colors.muted : b.ink
            font.weight: Font.DemiBold
            anchors.verticalCenter: parent.verticalCenter
        }
    }
}
