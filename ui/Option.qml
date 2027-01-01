// Something that is taken or not: a circle for one of several, a box for on or off.

import QtQuick

Rectangle {
    id: root

    property string text
    property bool taken: false
    property bool isRound: true
    // A colour it stands for.
    property string swatch

    signal tapped

    implicitWidth: label.implicitWidth + label.anchors.leftMargin + mark.width + 20
    implicitHeight: Math.max(76, label.implicitHeight + 24)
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
    Rectangle {
        anchors { left: mark.right; leftMargin: 16; verticalCenter: parent.verticalCenter }
        width: 40
        height: 40
        radius: 4
        color: visible ? root.swatch : "white"
        border { width: 2; color: "#606060" }
        visible: root.swatch !== ""
    }
    Words {
        id: label
        anchors {
            left: mark.right; right: parent.right; verticalCenter: parent.verticalCenter
            leftMargin: root.swatch === "" ? 16 : 72
        }
        text: root.text
        // A box says enough, and stays as wide as it was.
        font.bold: root.taken && root.isRound
        wrapMode: Text.Wrap
    }
    TapHandler {
        id: tap
        onTapped: root.tapped()
    }
}
