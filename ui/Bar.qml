// What is always in sight, beside each other: where one is, and the way elsewhere.

import QtQuick

Item {
    id: root

    // Groups of tabs, with a line between one and the next.
    property var groups: []
    readonly property var tabs: [].concat(...groups.map((group, n) => group.map((tab, m) => ({
        tab: tab, isFirst: n > 0 && m === 0
    }))))
    // What each has beside its text, so that all of them take the whole width.
    readonly property real spare: {
        const needed = tabs.reduce((sum, one) => sum + need(one.tab), 0);
        return tabs.length > 0 ? Math.max(0, width - needed) / tabs.length : 0;
    }

    signal tapped(var act)

    function need(tab) {
        return tab.icon ? 40 : metrics.advanceWidth(tab.text);
    }

    height: visible ? 88 : 0
    visible: tabs.length > 0

    FontMetrics {
        id: metrics
        font { pixelSize: 32; bold: true }
    }

    Row {
        id: row
        anchors.fill: parent

        Repeater {
            model: root.tabs

            Item {
                id: slot
                required property var modelData
                readonly property var tab: modelData.tab
                width: root.need(tab) + root.spare
                height: row.height

                Rectangle {
                    anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: 20; leftMargin: 0 }
                    width: 2
                    color: "black"
                    visible: slot.modelData.isFirst
                }
                Arrow {
                    anchors.centerIn: parent
                    visible: !!slot.tab.icon
                    isBack: slot.tab.icon === "back"
                }
                Text {
                    anchors.centerIn: parent
                    width: Math.min(implicitWidth, parent.width)
                    visible: !slot.tab.icon
                    text: slot.tab.text
                    font { pixelSize: 32; bold: slot.tab.taken }
                    elide: Text.ElideRight
                }
                Rectangle {
                    anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: 12 }
                    height: 5
                    color: "black"
                    visible: slot.tab.taken
                }
                TapHandler {
                    onTapped: root.tapped(slot.tab.act)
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
