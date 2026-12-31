// What one does on a screen most, at its top.

import QtQuick

Item {
    id: root

    // Its text and what it does; nothing on a screen without one.
    property var tab
    readonly property bool isNew: !!tab && tab.icon === "new"

    signal tapped(var act)

    width: isNew ? height : push.implicitWidth
    height: 76
    visible: !!tab

    Push {
        id: push
        anchors.fill: parent
        text: root.tab && !root.isNew ? root.tab.text : ""
        isBold: true
        onTapped: root.tapped(root.tab.act)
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
}
