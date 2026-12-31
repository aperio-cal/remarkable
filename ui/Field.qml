// A line to type in, under its name.

import QtQuick

Item {
    id: root

    property var block
    property var typed
    property bool isTyping: false

    signal typingIn
    signal done

    implicitHeight: name.height + frame.height + hint.height + 40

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
            echoMode: root.block.input === "secret" ? TextInput.Password : TextInput.Normal
            inputMethodHints: ({
                text: Qt.ImhNone,
                code: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText,
                number: Qt.ImhDigitsOnly,
                secret: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
            })[root.block.input]
            // A screen that is drawn anew has fields of its own.
            focus: root.isTyping
            onTextEdited: root.typed[root.block.id] = text
            onActiveFocusChanged: {
                if (activeFocus)
                    root.typingIn();
            }
            onAccepted: {
                root.typed[root.block.id] = text;
                focus = false;
                Qt.inputMethod.hide();
                root.done();
            }
            Component.onCompleted: {
                if (root.isTyping)
                    forceActiveFocus();
            }
        }
    }

    Text {
        id: hint
        anchors { left: parent.left; right: parent.right; top: frame.bottom }
        text: root.block.hint ?? ""
        font.pixelSize: 28
        wrapMode: Text.Wrap
        topPadding: 12
        height: text === "" ? 0 : implicitHeight
    }
}
