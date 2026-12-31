// A line to type in, under its name.

import QtQuick

Item {
    id: root

    property var block
    property var typed
    property bool isTyping: false

    signal typingIn
    signal done

    implicitHeight: name.height + frame.height + 40

    Text {
        id: name
        width: parent.width
        text: root.block.label
        font.pixelSize: 28
        wrapMode: Text.Wrap
        bottomPadding: 8
    }

    Rectangle {
        id: frame
        anchors { left: parent.left; right: parent.right; top: name.bottom }
        height: 96
        radius: 12
        border { width: input.activeFocus ? 5 : 3; color: "black" }

        TextInput {
            id: input
            anchors { fill: parent; leftMargin: 28; rightMargin: 28 }
            verticalAlignment: TextInput.AlignVCenter
            font.pixelSize: 34
            clip: true
            text: root.typed[root.block.id] ?? root.block.value
            // A screen that is drawn anew has fields of its own.
            focus: root.isTyping
            onTextEdited: root.typed[root.block.id] = text
            onActiveFocusChanged: {
                if (activeFocus)
                    root.typingIn();
            }
            onAccepted: {
                root.typed[root.block.id] = text;
                root.done();
            }
            Component.onCompleted: {
                if (root.isTyping)
                    forceActiveFocus();
            }
        }
    }
}
