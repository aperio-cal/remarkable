// What is on the screen comes from the app whole (`src/screen.rs`); here it is drawn, and what is
// tapped goes back. Nothing is decided here. All sizes are those of the Paper Pro Move.

import QtQuick

Item {
    id: root

    property var screen: null
    // How much of it the keyboard lies over, at the bottom.
    property real keyboard: 0
    // What is in the fields, by their ids.
    property var typed: ({})
    // The field the keyboard writes into.
    property string typing: ""
    // The pages one was on, by the names of the screens this one was opened from.
    property var pages: ({})
    // The tablet turns what it shows as it is held.
    readonly property bool isWide: width > height
    readonly property int margin: 32

    signal sent(var what)

    function tap(act) {
        root.typing = "";
        Qt.inputMethod.hide();
        root.sent({ tapped: { act: act, typed: root.typed } });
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
            // What the app put into a field since holds, and not what was typed there before. What
            // was typed into one that is gone is gone with it.
            const fields = body => body.reduce((held, block) => block.kind === "field" ? Object.assign(held, { [block.id]: block.value }) : held, {});
            const held = fields(root.screen.body);
            const now = fields(screen.body);
            for (const id of Object.keys(root.typed))
                if (!(id in now) || held[id] !== now[id])
                    delete root.typed[id];
        }
        root.screen = screen;
        body.show(screen.body, isAnother ? (root.pages[screen.name] ?? 0) : undefined);
    }

    Back {
        id: back
        anchors { left: parent.left; top: parent.top; leftMargin: root.margin - 12; topMargin: 24 }
        to: root.screen ? root.screen.back : undefined
        onTapped: act => root.tap(act)
    }

    Action {
        id: action
        anchors { right: parent.right; top: parent.top; rightMargin: root.margin; topMargin: 24 }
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
            leftMargin: back.visible ? 12 : root.margin; topMargin: 24
        }
        // Where it is wide the bar stands beside it.
        width: {
            const room = (action.visible ? action.x : parent.width) - 24 - x;
            return root.isWide && bar.visible ? Math.min(Math.ceil(measure.advanceWidth) + 4, room * 0.5) : room;
        }
        height: Math.max(76, contentHeight)
        verticalAlignment: Text.AlignVCenter
        text: root.screen ? root.screen.title : ""
        font { pixelSize: root.isWide ? 32 : 40; bold: true }
        wrapMode: Text.Wrap
    }

    Bar {
        id: bar
        x: root.isWide ? title.x + title.width + 24 : 0
        y: root.isWide ? 18 : title.y + title.height + 8
        width: (root.isWide && action.visible ? action.x - 24 : parent.width) - x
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
            leftMargin: root.margin; rightMargin: root.margin; topMargin: 8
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
            leftMargin: root.margin; rightMargin: root.margin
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
        anchors.bottomMargin: root.keyboard
        page: body.page
        count: body.pageCount
        onTurned: by => body.turn(by)
    }
}
