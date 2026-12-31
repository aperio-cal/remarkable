// Names what is below it. One that can hide that has an arrow before it.

import QtQuick

Item {
    id: root

    property var block

    signal tapped(var act)

    implicitHeight: name.height + 52

    Arrow {
        id: arrow
        anchors { left: parent.left; leftMargin: 36 * root.block.depth; verticalCenter: name.verticalCenter }
        // To the side where something is hidden, else down to it.
        rotation: root.block.folded ? 0 : 90
        scale: 0.7
        visible: root.block.folded !== undefined
    }
    Text {
        id: name
        anchors {
            left: arrow.visible ? arrow.right : parent.left; right: parent.right; bottom: parent.bottom
            leftMargin: arrow.visible ? 12 : 36 * root.block.depth
            bottomMargin: 12
        }
        text: root.block.text
        font { pixelSize: root.block.depth > 0 ? 32 : 36; bold: true }
        wrapMode: Text.Wrap
    }
    TapHandler {
        enabled: !!root.block.act
        onTapped: root.tapped(root.block.act)
    }
}
