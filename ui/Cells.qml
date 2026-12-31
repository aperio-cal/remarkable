// What one finds by its place: the days of a month, the hours of a day.

import QtQuick

Column {
    id: root

    property var block

    signal tapped(var act)

    bottomPadding: 16

    Words {
        width: parent.width
        text: root.block.label
        font.pixelSize: 28
        bottomPadding: 8
        visible: text !== ""
    }
    Flow {
        width: parent.width

        Repeater {
            model: root.block.cells

            Item {
                id: cell
                required property var modelData
                width: Math.floor(root.width / root.block.columns)
                height: 88

                Rectangle {
                    anchors.centerIn: parent
                    width: Math.min(parent.width, 112) - 12
                    height: 78
                    radius: 12
                    border { width: cell.modelData.taken ? 5 : 0; color: "black" }
                    color: tap.pressed ? "#dddddd" : "white"
                }
                Words {
                    anchors.centerIn: parent
                    text: cell.modelData.text
                    color: cell.modelData.is_faint ? "#707070" : "black"
                    font {
                        pixelSize: cell.modelData.act ? 36 : 28
                        bold: cell.modelData.taken || cell.modelData.is_today
                        underline: cell.modelData.is_today
                    }
                }
                TapHandler {
                    id: tap
                    enabled: !!cell.modelData.act
                    onTapped: root.tapped(cell.modelData.act)
                }
            }
        }
    }
}
