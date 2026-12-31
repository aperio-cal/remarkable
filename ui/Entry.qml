// An appointment or a task: when, then what it is and where it is kept.

import QtQuick

Item {
    id: root

    property var entry

    implicitHeight: Math.max(when.height, what.height) + 32

    Column {
        id: when
        anchors { left: parent.left; top: parent.top; topMargin: 16 }
        width: 148

        Text {
            width: parent.width
            text: root.entry.from
            font { pixelSize: 32; bold: true }
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: 22
        }
        Text {
            width: parent.width
            text: root.entry.to ?? ""
            font.pixelSize: 28
            visible: text !== ""
        }
    }
    Rectangle {
        id: stripe
        anchors { left: when.right; top: parent.top; bottom: parent.bottom; topMargin: 16; bottomMargin: 16 }
        width: 10
        radius: 3
        color: root.entry.color ?? "black"
    }
    Mark {
        id: mark
        anchors { left: stripe.right; leftMargin: 20; top: parent.top; topMargin: 20 }
        progress: root.entry.state ?? ""
    }
    Column {
        id: what
        anchors {
            left: mark.right; right: parent.right; top: parent.top
            leftMargin: mark.visible ? 16 : 0
            topMargin: 16
        }

        Text {
            width: parent.width
            text: root.entry.title
            font { pixelSize: 34; strikeout: root.entry.is_off }
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }
        Text {
            width: parent.width
            text: root.entry.detail
            font.pixelSize: 26
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            visible: text !== ""
        }
    }
    Rectangle {
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 1
        color: "#808080"
    }
}
