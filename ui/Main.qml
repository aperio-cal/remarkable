// What AppLoad starts: it speaks with the app, and has the app's own interface drawn.
//
// Qt keeps what it once read of an interface, also when all of it was replaced since. That is why
// the app names the folder its interface is in, which no other version has. This file alone stays
// where it is, so it has to get along with every version.

import QtQuick
import net.asivery.AppLoad 1.0

Rectangle {
    id: root

    // AppLoad asks for these two.
    signal close
    function unloading() {
        loader.terminate();
    }

    // What came of a message whose end is still on its way.
    property string parts: ""

    function send(what) {
        loader.sendMessage(1, JSON.stringify(what));
    }

    anchors.fill: parent
    color: "white"

    AppLoad {
        id: loader
        applicationID: "com.aperio.remarkable"

        onMessageReceived: (kind, text) => {
            root.parts += text;
            if (kind !== 1)
                return;
            const screen = JSON.parse(root.parts);
            root.parts = "";
            if (sheet.item === null)
                sheet.source = Qt.resolvedUrl(screen.ui ? "../" + screen.ui + "/Sheet.qml" : "Sheet.qml");
            sheet.item.show(screen);
        }
    }

    // The app may still be starting, and hears nothing before it is there.
    Timer {
        interval: 300
        repeat: true
        triggeredOnStart: true
        running: sheet.item === null
        onTriggered: root.send({ hello: { language: Qt.locale().name } })
    }

    Loader {
        id: sheet
        anchors.fill: parent
    }

    Connections {
        target: sheet.item

        function onSent(what) {
            root.send(what);
        }
    }
}
