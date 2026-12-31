// One of several, under the name of what is chosen.

import QtQuick

Column {
    id: root

    property var block

    signal tapped(var act)

    bottomPadding: 28

    Text {
        width: parent.width
        text: root.block.label
        font.pixelSize: 28
        wrapMode: Text.Wrap
        bottomPadding: 8
    }
    Repeater {
        model: root.block.options

        Option {
            required property var modelData
            width: root.width
            text: modelData.text
            taken: modelData.taken
            onTapped: root.tapped(modelData.act)
        }
    }
}
