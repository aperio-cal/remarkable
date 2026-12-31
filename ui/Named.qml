// What a field or a line of a form is called, before it.

import QtQuick

Words {
    // How much of the width it takes.
    readonly property int room: 300

    width: room
    font.pixelSize: 28
    wrapMode: Text.Wrap
    rightPadding: 16
}
