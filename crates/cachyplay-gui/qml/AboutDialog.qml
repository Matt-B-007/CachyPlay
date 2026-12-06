// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// About CachyPlay.
QQC2.Dialog {
    id: dlg
    parent: QQC2.Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(Kirigami.Units.gridUnit * 30, parent ? parent.width - Kirigami.Units.gridUnit * 2 : 600)
    modal: true
    padding: 0
    readonly property var o: App.overview || ({})
    readonly property var u: App.update || ({})
    contentItem: ColumnLayout {
        spacing: 0
        // The rendered ribs, edge to edge.
        Image {
            Layout.fillWidth: true
            Layout.preferredHeight: width / 5
            source: "qrc:/cachyplay/renders/about-" + (Colors.dark ? "dark" : "light") + ".jpg"
            fillMode: Image.PreserveAspectCrop
            // Its size comes from the dialog, not the picture: no loop between the two.
            Layout.preferredWidth: 0
            sourceSize.width: Math.ceil(width * Screen.devicePixelRatio)
        }
        ColumnLayout {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.gridUnit
            spacing: Kirigami.Units.largeSpacing
            RowLayout {
                spacing: Kirigami.Units.largeSpacing
                Image {
                    source: "qrc:/cachyplay/logo.svg"
                    sourceSize.width: Kirigami.Units.iconSizes.large
                    sourceSize.height: Kirigami.Units.iconSizes.large
                }
                ColumnLayout {
                    spacing: 0
                    Kirigami.Heading { text: "CachyPlay"; level: 2 }
                    Para {
                        muted: true
                        say: "Version " + (App.info.version || dlg.o.version || "") + (dlg.u.channel ? " · " + Words.channelName[dlg.u.channel] + " channel" : "")
                    }
                }
            }
            Para { say: "One-click game tuning, crash help and bug reports for CachyOS. It never changes your system: every change it makes to a game can be undone." }
            GridLayout {
                columns: 2
                columnSpacing: Kirigami.Units.gridUnit
                Layout.fillWidth: true
                QQC2.Label { text: "Installed at"; color: Colors.muted }
                Para { say: dlg.o.installed_cli || "Not installed yet" }
                QQC2.Label { text: "Licence"; color: Colors.muted }
                Para { say: "GPL-3.0-or-later (free software: you may share and change it)" }
                QQC2.Label { text: "Source"; color: Colors.muted }
                Para { say: "github.com/" + (App.info.repo || "Matt-B-007/CachyPlay") }
                QQC2.Label { text: "Window"; color: Colors.muted }
                Para { say: "Qt, Kirigami and Breeze (KDE). Artwork rendered in Blender." }
            }
            CButton { kind: "primary"; text: "Close"; Layout.alignment: Qt.AlignRight; run: () => dlg.close() }
        }
    }
}
