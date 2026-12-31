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
        body.show(screen.body, isAnother ? (root.pages[screen.name] ?? 0) : undefined);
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

    // The sheet lies as the tablet is held for it: some are wider than high.
    Item {
        id: sheet

        readonly property bool isTurned: !!(root.screen && root.screen.is_turned)
        readonly property int margin: 32

        anchors.centerIn: parent
        width: isTurned ? root.height : root.width
        height: isTurned ? root.width : root.height
        rotation: isTurned ? 90 : 0

        Back {
            id: back
            anchors { left: parent.left; top: parent.top; leftMargin: sheet.margin - 12; topMargin: 24 }
            to: root.screen ? root.screen.back : undefined
            onTapped: act => root.tap(act)
        }

        Action {
            id: action
            anchors { right: parent.right; top: parent.top; rightMargin: sheet.margin; topMargin: 24 }
            tab: root.screen ? root.screen.action : undefined
            onTapped: act => root.tap(act)
        }

        TextMetrics {
            id: measure
            font: title.font
            text: title.text
        }

        Words {
            id: title
            anchors {
                left: back.visible ? back.right : parent.left; top: parent.top
                leftMargin: back.visible ? 12 : sheet.margin; topMargin: 24
            }
            // On a wide sheet the bar stands beside it.
            width: {
                const room = (action.visible ? action.x : parent.width) - 24 - x;
                return sheet.isTurned && bar.visible ? Math.min(Math.ceil(measure.advanceWidth) + 4, room * 0.5) : room;
            }
            height: Math.max(76, contentHeight)
            verticalAlignment: Text.AlignVCenter
            text: root.screen ? root.screen.title : ""
            font { pixelSize: sheet.isTurned ? 32 : 40; bold: true }
            wrapMode: Text.Wrap
        }

        Bar {
            id: bar
            x: sheet.isTurned ? title.x + title.width + 24 : 0
            y: sheet.isTurned ? 18 : title.y + title.height + 8
            width: (sheet.isTurned && action.visible ? action.x - 24 : parent.width) - x
            groups: root.screen ? (root.screen.bar ?? []) : []
            onTapped: act => root.tap(act)
        }

        Rectangle {
            id: rule
            y: Math.max(title.y + title.height + 8, bar.y + bar.height)
            width: parent.width
            height: 2
            color: "black"
            visible: bar.visible
        }

        Body {
            id: body
            anchors {
                left: parent.left; right: parent.right; top: rule.bottom; bottom: notice.top
                leftMargin: sheet.margin; rightMargin: sheet.margin; topMargin: 8
            }
            whole: height + pages.height - pages.least
            arrows: pages.most - pages.least
            typed: root.typed
            typing: root.typing
            onTapped: act => root.tap(act)
            onTypingIn: id => root.typing = id
        }

        // In sight on every page, as it is about what was tapped.
        Rectangle {
            id: notice
            anchors {
                left: parent.left; right: parent.right; bottom: pages.top
                leftMargin: sheet.margin; rightMargin: sheet.margin
            }
            height: visible ? said.height : 0
            visible: said.text !== ""

            Rectangle {
                anchors { left: parent.left; right: parent.right; top: parent.top }
                height: 3
                color: "black"
            }
            Words {
                id: said
                width: parent.width
                text: root.screen ? (root.screen.notice ?? "") : ""
                font.pixelSize: 30
                wrapMode: Text.Wrap
                topPadding: 16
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
}
