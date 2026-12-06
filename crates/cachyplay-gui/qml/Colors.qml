// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import CachyPlay
import org.kde.kirigami as Kirigami

// Every colour the window uses. The window and text colours come from Plasma's colour scheme
// (Breeze, or the one the person picked). CachyPlay's own: the accent (aerospace orange), and the
// green, red and link blue where Breeze's are too faint for small text on a card (each at least
// 4.5:1, checked by the tests). No colour is written anywhere else (also checked).
QtObject {
    readonly property color window: Kirigami.Theme.backgroundColor
    readonly property color text: Kirigami.Theme.textColor
    // Quieter text: the text colour, a little see-through. (Plasma's "disabled" grey is meant for
    // things you can't use, and is too faint to read on a card.)
    readonly property real mutedStrength: 0.7
    readonly property color muted: Qt.rgba(text.r, text.g, text.b, mutedStrength)
    readonly property bool dark: (0.299 * window.r + 0.587 * window.g + 0.114 * window.b) < 0.5

    // CachyPlay's accent and the ink on filled accent buttons: dark ink on the bright orange in a
    // dark theme, white on the deeper orange in a light theme (both at least 4.5:1).
    readonly property color accent: dark ? "#FF7A45" : "#B23A0A"
    readonly property color accentInk: dark ? "#0C1016" : "#FFFFFF"
    readonly property color accentSoft: Qt.rgba(accent.r, accent.g, accent.b, 0.14)

    // Cards sit a little apart from the window, in both themes.
    readonly property color card: dark ? Qt.lighter(window, 1.18) : Qt.lighter(window, 1.06)
    readonly property color cardEdge: Qt.rgba(text.r, text.g, text.b, 0.10)
    readonly property color hover: Qt.rgba(text.r, text.g, text.b, 0.07)
    readonly property color selected: Qt.rgba(accent.r, accent.g, accent.b, 0.16)

    // The traffic lights: green runs fine, amber is testing a fix, red isn't working, grey unknown.
    readonly property color good: dark ? Kirigami.Theme.positiveTextColor : "#1F7A43"
    // Amber, kept apart from the orange accent so a warning never reads as the accent.
    readonly property color warn: dark ? "#FBBF24" : "#975A06"
    readonly property color bad: dark ? "#F27A86" : "#B8283A"
    readonly property color unknown: muted
    readonly property color info: dark ? Kirigami.Theme.linkColor : "#1F6FA3"
    // Text on a filled red button, and letters drawn over a cover picture.
    // Dark ink on the lighter red of a dark theme, white on the deeper red of a light one.
    readonly property color onDanger: dark ? "#0C1016" : "#FFFFFF"
    readonly property color onPicture: "#FFFFFF"
    readonly property color pictureShadow: Qt.rgba(0, 0, 0, 0.35)

    function light(name) {
        return name === "green" ? good : name === "yellow" ? warn : name === "red" ? bad : unknown
    }
    function level(name) {
        return name === "ok" || name === "good" ? good : name === "warn" ? warn : name === "bad" ? bad : info
    }
    // One colour per cause of a lag spike, the same in the chart and in the list.
    function cause(name) {
        return name === "heat" ? bad : name === "shaders" ? info : name === "memory" ? warn : name === "timer" ? accent : muted
    }
    function soft(c) { return Qt.rgba(c.r, c.g, c.b, 0.13) }
}
