// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A notice: its status icon (so amber never reads as the accent), what it's about, its buttons,
// and Dismiss (hidden until what it's about changes).
Rectangle {
    id: banner
    property var notice: ({})
    readonly property color tint: notice.kind === "bad" ? Colors.bad : notice.kind === "warn" ? Colors.warn : Colors.info
    Layout.fillWidth: true
    implicitHeight: body.implicitHeight + Kirigami.Units.largeSpacing * 2
    radius: Kirigami.Units.cornerRadius
    color: Colors.soft(tint)
    border.width: 1
    border.color: Qt.rgba(tint.r, tint.g, tint.b, 0.45)
    QQC2.ToolTip.text: notice.tip || ""
    QQC2.ToolTip.visible: !!notice.tip && hover.hovered
    HoverHandler { id: hover }
    ColumnLayout {
        id: body
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: Kirigami.Units.largeSpacing }
        spacing: Kirigami.Units.smallSpacing
        RowLayout {
            spacing: Kirigami.Units.largeSpacing
            Layout.fillWidth: true
            Kirigami.Icon {
                source: banner.notice.kind === "bad" ? "dialog-error" : banner.notice.kind === "warn" ? "dialog-warning" : "dialog-information"
                implicitWidth: Kirigami.Units.iconSizes.smallMedium
                implicitHeight: implicitWidth
                Layout.alignment: Qt.AlignTop
            }
            ColumnLayout {
                spacing: 0
                Layout.fillWidth: true
                Para { say: banner.notice.title || ""; strong: true }
                Para { say: banner.notice.text || ""; visible: !!banner.notice.text }
            }
        }
        Flow {
            Layout.fillWidth: true
            Layout.preferredWidth: 0 // width from its place, not its contents (no layout loop)
            Layout.leftMargin: Kirigami.Units.iconSizes.smallMedium + Kirigami.Units.largeSpacing
            spacing: Kirigami.Units.smallSpacing
            Repeater {
                model: App.keep(parent, "Banner.qml:48", banner.notice.actions || [])
                CButton {
                    required property var modelData
                    text: modelData.label
                    kind: modelData.primary ? "primary" : ""
                    tip: modelData.tip || ""
                    run: modelData.run
                }
            }
            CButton {
                visible: banner.notice.dismiss === true && !!banner.notice.id
                text: "Dismiss"
                tip: "Hidden until something about it changes"
                run: () => Notices.dismissNotice(banner.notice.id, banner.notice.key)
            }
        }
    }
}
