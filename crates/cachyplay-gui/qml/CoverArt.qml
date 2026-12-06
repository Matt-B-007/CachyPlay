// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import CachyPlay
import QtQuick.Controls as QQC2
import QtQuick.Window
import org.kde.kirigami as Kirigami

// A game's cover: Steam's picture when it has one, otherwise a CachyPlay cover with the game's
// first letters. Scaled to the size it's shown, so big pictures aren't kept in memory.
Rectangle {
    id: cover
    property string appId: ""
    property string name: ""
    property string file: ""
    radius: Kirigami.Units.cornerRadius
    color: Colors.hover
    clip: true
    function fetch() {
        file = ""
        const want = appId
        if (want) App.coverFile(want).then(f => { if (cover.appId === want) cover.file = f })
    }
    onAppIdChanged: fetch()
    Component.onCompleted: fetch()
    Image {
        anchors.fill: parent
        source: cover.file ? "file://" + cover.file : cover.appId ? App.renderedCover(cover.appId) : ""
        sourceSize.width: Math.ceil(cover.width * Screen.devicePixelRatio)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        cache: true
    }
    QQC2.Label {
        visible: !cover.file
        anchors.centerIn: parent
        text: Words.initials(cover.name)
        color: Colors.onPicture
        font.weight: Font.Bold
        font.pixelSize: Math.max(10, cover.width * 0.28)
        style: Text.Outline
        styleColor: Colors.pictureShadow
    }
}
