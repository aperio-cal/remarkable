// Turns the pages, where there are several.

import QtQuick

Item {
    id: root

    property int page: 0
    property int count: 1

    signal turned(int by)

    height: count > 1 ? 120 : 24
    visible: count > 1

    component Turn: Item {
        id: turn
        property int by
        readonly property bool isThere: root.page + by >= 0 && root.page + by < root.count
        width: root.width / 3
        height: root.height
        visible: isThere

        Arrow {
            anchors.centerIn: parent
            isBack: turn.by < 0
        }
        TapHandler {
            onTapped: root.turned(turn.by)
        }
    }

    Turn {
        anchors.left: parent.left
        by: -1
    }
    Text {
        anchors.centerIn: parent
        text: (root.page + 1) + " / " + root.count
        font.pixelSize: 30
    }
    Turn {
        anchors.right: parent.right
        by: 1
    }
}
