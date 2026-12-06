// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A button. `kind: "primary"` is the one main action (filled orange), `"danger"` removes or
// undoes something for good (filled red); anything else is a normal Breeze button.
QQC2.Button {
    property string kind: ""
    property string tip: ""
    property var run: null
    highlighted: kind !== ""
    Kirigami.Theme.highlightColor: kind === "danger" ? Colors.bad : Colors.accent
    Kirigami.Theme.highlightedTextColor: kind === "danger" ? Colors.onDanger : Colors.accentInk
    onClicked: if (run) run()
    QQC2.ToolTip.text: tip
    QQC2.ToolTip.visible: tip !== "" && hovered
    QQC2.ToolTip.delay: Kirigami.Units.toolTipDelay
    Accessible.name: text
}
