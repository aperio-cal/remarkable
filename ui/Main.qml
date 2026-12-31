// What is on the screen comes from the app whole (`src/screen.rs`); here it is drawn, and what is
// tapped goes back. Nothing is decided here.

import QtQuick
import net.asivery.AppLoad 1.0

Rectangle {
    id: root

    // AppLoad asks for these two.
    signal close
    function unloading() {
        loader.terminate();
    }

    property var screen: null
    // What came of a message whose end is still on its way.
    property string parts: ""
    // What is in the fields, by their ids.
    property var typed: ({})
    // The field the keyboard writes into.
    property string typing: ""

    function send(what) {
        loader.sendMessage(1, JSON.stringify(what));
    }

    function tap(act) {
        root.typing = "";
        Qt.inputMethod.hide();
        root.send({ tapped: { act: act, typed: root.typed } });
    }

    function show(screen) {
        const isAnother = root.screen === null || root.screen.name !== screen.name;
        if (isAnother) {
            root.typed = {};
            root.typing = "";
        }
        root.screen = screen;
        body.blocks = screen.body;
        if (isAnother)
            body.page = 0;
        if (screen.picture)
            picture.restart();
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
            const whole = root.parts;
            root.parts = "";
            root.show(JSON.parse(whole));
        }
    }

    // The app may still be starting, and hears nothing before it is there.
    Timer {
        interval: 300
        repeat: true
        triggeredOnStart: true
        running: root.screen === null
        onTriggered: root.send({ hello: { language: Qt.locale().name } })
    }

    // Once everything is laid out.
    Timer {
        id: picture
        interval: 300
        onTriggered: root.grabToImage(result => result.saveToFile(root.screen.picture))
    }

    Text {
        id: title
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 48 }
        text: root.screen ? root.screen.title : ""
        font.pixelSize: 52
        font.bold: true
        wrapMode: Text.Wrap
    }

    Body {
        id: body
        anchors {
            left: parent.left; right: parent.right; top: title.bottom; bottom: pages.top
            leftMargin: 48; rightMargin: 48; topMargin: 32
        }
        typed: root.typed
        typing: root.typing
        onTapped: act => root.tap(act)
        onTypingIn: id => root.typing = id
    }

    Pages {
        id: pages
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        // The keyboard lies over the lower part.
        anchors.bottomMargin: Qt.inputMethod.visible ? Qt.inputMethod.keyboardRectangle.height : 0
        page: body.page
        count: body.pageCount
        onTurned: by => body.turn(by)
    }
}
