// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// A paragraph: wraps, fills the width, and writes names ending in s the right way ("Moon
// Sweepers' fix"). `muted` for the quieter text under a heading.
QQC2.Label {
    property string say: ""
    property bool muted: false
    property bool strong: false
    property bool small: false
    text: Words.possessives(say)
    textFormat: Text.PlainText
    wrapMode: Text.Wrap
    Layout.fillWidth: true
    color: muted ? Colors.muted : Colors.text
    font.weight: strong ? Font.DemiBold : Font.Normal
    font.pointSize: small ? Kirigami.Theme.smallFont.pointSize : Kirigami.Theme.defaultFont.pointSize
}
