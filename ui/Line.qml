// A value beside its name. It is chosen on a screen of its own.

import QtQuick

Rectangle {
    id: root

    property var block

    signal tapped(var act)

    implicitHeight: Math.max(76, name.height + 24, value.height + hint.height + 24)
    color: tap.pressed ? "#dddddd" : "white"

    Named {
        id: name
        anchors { left: parent.left; verticalCenter: value.verticalCenter }
        text: root.block.label
    }
    Words {
        id: value
        anchors {
            left: name.right; right: arrow.visible ? arrow.left : parent.right; verticalCenter: parent.verticalCenter
            verticalCenterOffset: -hint.height / 2
        }
        text: root.block.value
        wrapMode: Text.Wrap
    }
    Words {
        id: hint
        anchors { left: name.right; right: value.right; top: value.bottom }
        height: text === "" ? 0 : implicitHeight
        text: root.block.hint ?? ""
        font.pixelSize: 26
        wrapMode: Text.Wrap
    }
    Arrow {
        id: arrow
        anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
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
