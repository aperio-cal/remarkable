// One of several, or any number of them, beside each other as far as there is room.

import QtQuick

Column {
    id: root

    property var block

    signal tapped(var act)

    topPadding: 16
    bottomPadding: 12

    Text {
        width: parent.width
        text: root.block.label
        font.pixelSize: 26
        wrapMode: Text.Wrap
        visible: text !== ""
    }
    Flow {
        width: parent.width
        // The days of a week fit beside each other.
        spacing: 4

        Repeater {
            model: root.block.options

            Option {
                required property var modelData
                width: Math.min(root.width, implicitWidth)
                text: modelData.text
                swatch: modelData.color ?? ""
                taken: modelData.taken
                isRound: !root.block.several
                onTapped: root.tapped(modelData.act)
            }
        }
    }
}
