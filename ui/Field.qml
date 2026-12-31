// To type in: a line beside its name, or as many as it takes below it.

import QtQuick

Item {
    id: root

    property var block
    property var typed
    property bool isTyping: false
    readonly property bool isLong: block.input === "long"

    signal typingIn
    signal done

    implicitHeight: hint.y + hint.height + 8

    function finish() {
        root.typed[root.block.id] = input.text;
        input.focus = false;
        Qt.inputMethod.hide();
        root.done();
    }

    Named {
        id: name
        y: root.isLong ? 8 : frame.y + (frame.height - height) / 2
        width: root.isLong ? root.width : room
        text: root.block.label
    }

    Rectangle {
        id: frame
        x: root.isLong ? 0 : name.width
        y: root.isLong ? name.y + name.height + 4 : 8
        width: root.width - x - (push.visible ? push.width + 16 : 0)
        height: root.isLong ? Math.max(160, area.contentHeight + 32) : Math.max(76, name.height)
        radius: 12
        border { width: input.activeFocus || area.activeFocus ? 5 : 3; color: "black" }

        TextEdit {
            id: area
            anchors { fill: parent; leftMargin: 20; rightMargin: 20; topMargin: 16 }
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
            anchors { fill: parent; leftMargin: 20; rightMargin: 20 }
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
            onAccepted: root.finish()
            Component.onCompleted: {
                if (root.isTyping && !root.isLong)
                    forceActiveFocus();
            }
        }
    }

    // The same as the key for "done".
    Push {
        id: push
        anchors { right: parent.right; verticalCenter: frame.verticalCenter }
        text: root.block.button ?? ""
        visible: text !== ""
        onTapped: root.finish()
    }

    Words {
        id: hint
        y: frame.y + frame.height
        width: parent.width
        height: text === "" ? 0 : implicitHeight
        text: root.block.hint ?? ""
        font.pixelSize: 26
        wrapMode: Text.Wrap
        topPadding: 4
    }
}
