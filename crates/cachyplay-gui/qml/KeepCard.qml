// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import org.kde.kirigami as Kirigami

// Where a working fix lives, and "Keep this fix in Steam" with its Undo: for a game that works with
// a fix, and for one that broke again while its fix is kept there.
Card {
    id: card
    property var d: null
    property var ins: null
    readonly property var p: ins ? ins.progress : null
    readonly property var home: p ? Facts.fixHome(d, ins) : null
    visible: !!home && (p.stage === "works_with_fix" || !!home.can_undo || (!!home.in_steam && !d.summary.enabled && !!p.fix_label))
    GridLayout {
        Layout.fillWidth: true
        columns: (parent ? parent.width : width) > Kirigami.Units.gridUnit * 30 ? 2 : 1
        columnSpacing: Kirigami.Units.gridUnit
        FixHomeBlock { d: card.d; home: card.home || ({}); Layout.alignment: Qt.AlignTop }
        KeepBlock { d: card.d; home: card.home || ({}); Layout.alignment: Qt.AlignTop }
    }
}
