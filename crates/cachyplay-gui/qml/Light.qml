// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import org.kde.kirigami as Kirigami

// A status dot: green runs fine, amber is testing, red isn't working, grey isn't known yet.
Rectangle {
    property string light: "grey"
    implicitWidth: Kirigami.Units.smallSpacing * 2
    implicitHeight: implicitWidth
    radius: width / 2
    color: Colors.light(light)
}
