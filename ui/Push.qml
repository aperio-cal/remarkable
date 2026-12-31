// Something to press.

import QtQuick

Rectangle {
    id: root

    property string text
    property bool isBold: false

    signal tapped

    implicitWidth: label.implicitWidth + 64
    implicitHeight: 76
    radius: 12
    border { width: 3; color: "black" }
    color: tap.pressed ? "#dddddd" : "white"

    Words {
        id: label
        anchors { fill: parent; leftMargin: 16; rightMargin: 16 }
        text: root.text
        font.bold: root.isBold
        elide: Text.ElideRight
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    TapHandler {
        id: tap
        onTapped: root.tapped()
    }
}
