// A value under its name. It is chosen on a screen of its own.

import QtQuick

Rectangle {
    id: root

    property var block

    signal tapped(var act)

    implicitHeight: what.height + 32
    color: tap.pressed ? "#dddddd" : "white"

    Column {
        id: what
        anchors { left: parent.left; right: arrow.visible ? arrow.left : parent.right; top: parent.top; topMargin: 16 }

        Text {
            width: parent.width
            text: root.block.label
            font.pixelSize: 26
            wrapMode: Text.Wrap
        }
        Text {
            width: parent.width
            text: root.block.value
            font.pixelSize: 34
            wrapMode: Text.Wrap
        }
        Text {
            width: parent.width
            text: root.block.hint ?? ""
            font.pixelSize: 26
            wrapMode: Text.Wrap
            visible: text !== ""
        }
    }
    Arrow {
        id: arrow
        anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
        scale: 0.7
        visible: !!root.block.act
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 1
        color: "#808080"
    }
    TapHandler {
        id: tap
        enabled: !!root.block.act
        onTapped: root.tapped(root.block.act)
    }
}
