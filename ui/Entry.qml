// An appointment or a task: when, then what it is and where it is kept.

import QtQuick

Item {
    id: root

    property var entry

    signal tapped(var act)

    implicitHeight: Math.max(when.height, what.height, mark.visible ? 64 : 0) + 24

    Column {
        id: when
        anchors { left: parent.left; leftMargin: 36 * root.entry.depth; top: parent.top; topMargin: 12 }
        // In step with the others, though it has no time itself.
        width: root.entry.from === undefined ? 0 : 148

        Words {
            width: parent.width
            text: root.entry.from ?? ""
            font { pixelSize: 32; bold: true }
            rightPadding: 12
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: 22
        }
        Words {
            width: parent.width
            text: root.entry.to ?? ""
            font.pixelSize: 28
            visible: text !== ""
        }
    }
    Rectangle {
        id: stripe
        anchors { left: when.right; top: parent.top; bottom: parent.bottom; topMargin: 12; bottomMargin: 12 }
        width: 10
        radius: 3
        color: root.entry.color ?? "black"
        // A pale one is seen as well.
        border { width: 1; color: "#606060" }
    }
    Mark {
        id: mark
        anchors { left: stripe.right; leftMargin: 20; top: parent.top; topMargin: 16 }
        progress: root.entry.is_pressed ? "pressed" : (root.entry.state ?? "")
    }
    TapHandler {
        enabled: !!root.entry.act
        onTapped: root.tapped(root.entry.act)
    }
    // A finger needs more room than the box takes.
    Item {
        anchors { left: when.right; right: what.left; top: parent.top; bottom: parent.bottom }
        visible: mark.visible

        TapHandler {
            enabled: !!root.entry.press
            // Not the rest of it as well.
            gesturePolicy: TapHandler.ReleaseWithinBounds
            onTapped: root.tapped(root.entry.press)
        }
    }
    Column {
        id: what
        anchors {
            left: mark.right; right: parent.right; top: parent.top
            leftMargin: mark.visible ? 24 : 0
            topMargin: 12
        }

        Words {
            width: parent.width
            text: root.entry.title
            font { pixelSize: 34; strikeout: root.entry.is_off }
            wrapMode: Text.Wrap
            maximumLineCount: 3
            elide: Text.ElideRight
        }
        Words {
            width: parent.width
            text: root.entry.detail.join(" · ")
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
