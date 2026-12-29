// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Layouts
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

// The time at the start of a row ("Yesterday, 20:30"): a column as wide as the longest time in
// this font, so the rows line up and a wide font never pushes the words over the text beside it.
QQC2.Label {
    id: when
    color: Colors.muted
    TextMetrics { id: widest; font: when.font; text: App.hour12 ? "Yesterday, 12:59 PM" : "Yesterday, 23:59" }
    Layout.preferredWidth: Math.ceil(Math.max(widest.advanceWidth, implicitWidth)) + Kirigami.Units.smallSpacing
}
