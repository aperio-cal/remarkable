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
    // The pages one was on, by the names of the screens this one was opened from.
    property var pages: ({})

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
            if (root.screen !== null)
                root.pages[root.screen.name] = body.page;
            // Only the way back is of use.
            const kept = Object.keys(root.pages).filter(name => (screen.name + "/").startsWith(name + "/"));
            root.pages = kept.reduce((pages, name) => Object.assign(pages, { [name]: root.pages[name] }), {});
        } else {
            // What the app put into a field since holds, and not what was typed there before.
            const held = root.screen.body.reduce((held, block) => Object.assign(held, { [block.id]: block.value }), {});
            for (const block of screen.body)
                if (block.kind === "field" && held[block.id] !== block.value)
                    delete root.typed[block.id];
        }
        root.screen = screen;
        body.blocks = screen.body;
        if (isAnother)
            body.page = root.pages[screen.name] ?? 0;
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

    Back {
        id: back
        anchors { left: parent.left; top: parent.top; leftMargin: 48; topMargin: 24 }
        to: root.screen ? root.screen.back : undefined
        onTapped: act => root.tap(act)
    }

    Action {
        id: action
        anchors { right: parent.right; top: parent.top; rightMargin: 48; topMargin: 36 }
        tab: root.screen ? root.screen.action : undefined
        onTapped: act => root.tap(act)
    }

    Text {
        id: title
        anchors {
            left: parent.left; right: action.visible && !back.visible ? action.left : parent.right
            top: back.bottom; margins: 48; topMargin: 24
            rightMargin: action.visible && !back.visible ? 24 : 48
        }
        text: root.screen ? root.screen.title : ""
        font.pixelSize: 44
        font.bold: true
        wrapMode: Text.Wrap
    }

    Bar {
        id: bar
        anchors { left: parent.left; right: parent.right; top: title.bottom; topMargin: 16 }
        groups: root.screen ? (root.screen.bar ?? []) : []
        onTapped: act => root.tap(act)
    }

    Body {
        id: body
        anchors {
            left: parent.left; right: parent.right; top: bar.bottom; bottom: notice.top
            leftMargin: 48; rightMargin: 48; topMargin: 16
        }
        typed: root.typed
        typing: root.typing
        onTapped: act => root.tap(act)
        onTypingIn: id => root.typing = id
    }

    // In sight on every page, as it is about what was tapped.
    Rectangle {
        id: notice
        anchors { left: parent.left; right: parent.right; bottom: pages.top; leftMargin: 48; rightMargin: 48 }
        height: visible ? said.height : 0
        visible: said.text !== ""

        Rectangle {
            anchors { left: parent.left; right: parent.right; top: parent.top }
            height: 3
            color: "black"
        }
        Text {
            id: said
            width: parent.width
            text: root.screen ? (root.screen.notice ?? "") : ""
            font.pixelSize: 32
            wrapMode: Text.Wrap
            topPadding: 24
            bottomPadding: 12
        }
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
