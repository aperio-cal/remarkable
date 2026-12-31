// To type in, under its name: a line, or as many as it takes.

import QtQuick

Item {
    id: root

    property var block
    property var typed
    property bool isTyping: false
    readonly property bool isLong: block.input === "long"

    signal typingIn
    signal done

    implicitHeight: name.height + frame.height + hint.height + 40

    Text {
        id: name
        width: parent.width
        text: root.block.label
        font.pixelSize: 28
        wrapMode: Text.Wrap
        // Apart from what stands above it.
        topPadding: 16
        bottomPadding: 8
    }

    Rectangle {
        id: frame
        anchors { left: parent.left; right: parent.right; top: name.bottom }
        height: root.isLong ? Math.max(240, area.contentHeight + 48) : 96
        radius: 12
        border { width: input.activeFocus || area.activeFocus ? 5 : 3; color: "black" }

        TextEdit {
            id: area
            anchors { fill: parent; leftMargin: 28; rightMargin: 28; topMargin: 24 }
            font.pixelSize: 34
            wrapMode: TextEdit.Wrap
            visible: root.isLong
            text: root.isLong ? (root.typed[root.block.id] ?? root.block.value) : ""
            focus: root.isLong && root.isTyping
            onTextChanged: {
                if (activeFocus)
                    root.typed[root.block.id] = text;
            }
            onActiveFocusChanged: {
                if (activeFocus)
                    root.typingIn();
            }
            Component.onCompleted: {
                if (root.isLong && root.isTyping)
                    forceActiveFocus();
            }
        }

        TextInput {
            id: input
            anchors { fill: parent; leftMargin: 28; rightMargin: 28 }
            verticalAlignment: TextInput.AlignVCenter
            font.pixelSize: 34
            clip: true
            visible: !root.isLong
            text: root.typed[root.block.id] ?? root.block.value
            echoMode: root.block.input === "secret" ? TextInput.Password : TextInput.Normal
            inputMethodHints: ({
                text: Qt.ImhNone,
                long: Qt.ImhNone,
                code: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText,
                number: Qt.ImhDigitsOnly,
                secret: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText | Qt.ImhSensitiveData
            })[root.block.input]
            // A screen that is drawn anew has fields of its own.
            focus: root.isTyping && !root.isLong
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
                if (root.isTyping && !root.isLong)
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
