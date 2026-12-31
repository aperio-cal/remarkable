// Something that is taken or not: a circle for one of several, a box for on or off.

import QtQuick

Rectangle {
    id: root

    property string text
    property bool taken: false
    property bool isRound: true

    signal tapped

    implicitHeight: Math.max(96, label.implicitHeight + 40)
    color: tap.pressed ? "#dddddd" : "white"

    Rectangle {
        id: mark
        anchors { left: parent.left; verticalCenter: parent.verticalCenter }
        width: 40
        height: 40
        radius: root.isRound ? 20 : 4
        border { width: 3; color: "black" }

        Rectangle {
            anchors { fill: parent; margins: 10 }
            radius: root.isRound ? 10 : 0
            color: "black"
            visible: root.taken
        }
    }
    Text {
        id: label
        anchors {
            left: mark.right; right: parent.right; verticalCenter: parent.verticalCenter
            leftMargin: 24
        }
        text: root.text
        font.pixelSize: 34
        font.bold: root.taken
        wrapMode: Text.Wrap
    }
    TapHandler {
        id: tap
        onTapped: root.tapped()
    }
}
