// The way back, where a screen has one: an arrow before the title.

import QtQuick

Item {
    id: root

    // What it is called and does; nothing on a screen without one.
    property var to

    signal tapped(var act)

    width: 52
    height: 76
    visible: !!to

    Arrow {
        anchors.centerIn: parent
        isBack: true
    }
    TapHandler {
        // Easier to hit than the arrow is large.
        margin: 24
        onTapped: root.tapped(root.to.act)
    }
}
