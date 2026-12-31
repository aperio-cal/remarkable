// What is always in sight, beside each other: the way through the calendar.

import QtQuick

Item {
    id: root

    property var tabs: []

    signal tapped(var act)

    height: tabs.length > 0 ? 88 : 0
    visible: tabs.length > 0

    Row {
        id: row
        anchors.fill: parent

        Repeater {
            model: root.tabs

            Item {
                id: tab
                required property var modelData
                // An arrow needs less than a word.
                readonly property real share: modelData.icon ? 0.7 : 1
                width: root.width * share / root.tabs.reduce((sum, one) => sum + (one.icon ? 0.7 : 1), 0)
                height: row.height

                Arrow {
                    anchors.centerIn: parent
                    visible: !!tab.modelData.icon
                    isBack: tab.modelData.icon === "back"
                }
                Text {
                    anchors.centerIn: parent
                    width: parent.width - 8
                    visible: !tab.modelData.icon
                    text: tab.modelData.text
                    font { pixelSize: 32; bold: tab.modelData.taken }
                    horizontalAlignment: Text.AlignHCenter
                    elide: Text.ElideRight
                }
                Rectangle {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12 }
                    height: 5
                    color: "black"
                    visible: tab.modelData.taken
                }
                TapHandler {
                    onTapped: root.tapped(tab.modelData.act)
                }
            }
        }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 2
        color: "black"
    }
}
