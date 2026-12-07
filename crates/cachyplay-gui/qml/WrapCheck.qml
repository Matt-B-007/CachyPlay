// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2

// A check box whose words wrap onto more lines instead of holding the row (and the whole card)
// wider than the window. Looks like Plasma's own check box otherwise.
QQC2.CheckBox {
    id: box
    Layout.fillWidth: true
    contentItem: QQC2.Label {
        text: box.text
        wrapMode: Text.Wrap
        verticalAlignment: Text.AlignVCenter
        leftPadding: box.indicator && !box.mirrored ? box.indicator.width + box.spacing : 0
        rightPadding: box.indicator && box.mirrored ? box.indicator.width + box.spacing : 0
        color: box.enabled ? Colors.text : Colors.muted
    }
}
