// The way back, where a screen has one.

import QtQuick

Item {
    id: root

    // Its text and what it does; nothing on a screen without one.
    property var to

    signal tapped(var act)

    width: 48 + label.width
    height: to ? 72 : 0
    visible: !!to

    Arrow {
        anchors.verticalCenter: parent.verticalCenter
        isBack: true
    }
    Text {
        id: label
        anchors { verticalCenter: parent.verticalCenter; left: parent.left; leftMargin: 48 }
        text: root.to ? root.to.text : ""
        font.pixelSize: 34
    }
    TapHandler {
        // Easier to hit than its text is large.
        margin: 24
        onTapped: root.tapped(root.to.act)
    }
}
