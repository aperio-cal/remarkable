// What one does on a screen most, at its top.

import QtQuick

Rectangle {
    id: root

    // Its text and what it does; nothing on a screen without one.
    property var tab
    readonly property bool isNew: !!tab && tab.icon === "new"

    signal tapped(var act)

    width: isNew ? height : label.implicitWidth + 64
    height: 76
    radius: 12
    visible: !!tab
    border { width: 3; color: "black" }
    color: tap.pressed ? "#dddddd" : "white"

    Text {
        id: label
        anchors.centerIn: parent
        text: root.tab ? root.tab.text : ""
        font { pixelSize: 34; bold: true }
        visible: !root.isNew
    }
    // A plus.
    Repeater {
        model: root.isNew ? [[36, 5], [5, 36]] : []

        Rectangle {
            required property var modelData
            anchors.centerIn: parent
            width: modelData[0]
            height: modelData[1]
            color: "black"
        }
    }
    TapHandler {
        id: tap
        margin: 20
        onTapped: root.tapped(root.tab.act)
    }
}
