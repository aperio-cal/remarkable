// The screen as this tablet needs it. The pixels of the others are larger than those of the Move,
// which everything is laid out for: there all of it is drawn smaller, so that type and buttons are
// as large in the hand, and more fits on.

import QtQuick

Item {
    id: root

    property real grain: 1

    signal sent(var what)

    function show(screen) {
        root.grain = screen.scale ?? 1;
        leaf.show(screen);
    }

    Leaf {
        id: leaf
        width: root.width / root.grain
        height: root.height / root.grain
        scale: root.grain
        transformOrigin: Item.TopLeft
        keyboard: Qt.inputMethod.visible ? Qt.inputMethod.keyboardRectangle.height / root.grain : 0
        onSent: what => root.sent(what)
    }
}
