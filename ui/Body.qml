// The blocks of a screen, one below the other. As large as it goes on one page; what is too long
// for that is in pages: scrolling smears on this display.

import QtQuick

Item {
    id: root

    property var blocks: []
    property var typed
    property string typing
    // How high it is with nothing but one page, and how much of that the arrows take that turn
    // several.
    property real whole: height
    property real arrows: 0
    property int page: 0
    // Where each page begins. None begins within a block, unless that is longer than a page.
    property var begins: [0]
    readonly property int pageCount: begins.length
    // The field that was typed into, until one turns the pages.
    property string typedInto: ""
    // How large everything is drawn. Smaller than the least nobody could read it.
    property real size: 1
    readonly property real least: 0.78
    // How high the blocks are at the least size, as a part of what they are at their own. At best
    // their lines are longer by as much as they are lower.
    property real gain: least * least
    // How high they were at the least size, where that was too much as well.
    property real tried: 0
    // Whether the blocks have their places. New ones all lie at the top at first.
    property bool isLaidOut: false
    // Whether it is still to be found out how large another screen is drawn.
    property bool isNew: false

    signal tapped(var act)
    signal typingIn(string id)

    // `page`: of another screen. The same one stays on its page, and as large as it was.
    function show(blocks, page) {
        tried = 0;
        if (page !== undefined) {
            size = 1;
            gain = least * least;
            isNew = blocks.length > 0;
            typedInto = "";
        }
        root.blocks = blocks;
        if (page !== undefined)
            root.page = page;
    }

    function turn(by) {
        typedInto = "";
        page = Math.max(0, Math.min(pageCount - 1, page + by));
    }

    // Whether `above` is the heading of `below`, or of what that one names.
    function names(above, below) {
        return above.kind === "heading" && (below.kind !== "heading" || above.depth < below.depth);
    }

    // Whether it is as large as it goes. Otherwise it is laid out anew first.
    function isSized() {
        const high = column.height;
        // Nothing moves while one types.
        if (typing !== "" || high * size <= whole + 1)
            return true;
        let next = least;
        if (size === least) {
            tried = high * size;
            next = 1;
        } else if (size === 1) {
            // Another try only where there is less of it.
            // What was typed since may have made it lower, which is not what the size did.
            if (tried > 0)
                gain = Math.min(least, tried / high);
            if (high * gain > whole)
                return true;
            // Lines only become fewer as there is more room beside each other.
            next = Math.max(least, Math.floor(whole / high * 100) / 100);
        }
        isLaidOut = false;
        size = next;
        return false;
    }

    function part() {
        if (!isLaidOut)
            return;
        for (let n = 0; n < rows.count; n++)
            if (rows.itemAt(n) === null)
                return;
        if (!isSized())
            return;
        // Whatever there is now: the arrows come and go with what comes of this.
        const room = (column.height * size <= whole + 1 ? whole : whole - arrows) / size;
        const all = [0];
        for (let n = 0; n < rows.count; n++) {
            const row = rows.itemAt(n);
            const begin = all[all.length - 1];
            if (row.y > begin && row.y + row.height > begin + room + 1) {
                // What names it goes along to the next page.
                let first = n;
                while (first > 0 && names(blocks[first - 1], blocks[first]))
                    first--;
                const above = rows.itemAt(first);
                all.push(above.y > begin ? above.y : row.y);
            }
            while (row.y + row.height > all[all.length - 1] + room + 1 && room > 0)
                all.push(all[all.length - 1] + room);
        }
        begins = all;
        page = Math.min(page, all.length - 1);
        // The keyboard takes room, and gives it back. The field it writes into stays in sight.
        const id = typing || typedInto;
        const written = blocks.findIndex(block => block.kind === "field" && block.id === id);
        if (written >= 0)
            page = all.filter(begin => begin <= rows.itemAt(written).y).length - 1;
        isNew = false;
    }

    onBlocksChanged: isLaidOut = false
    onTypingChanged: {
        if (typing !== "")
            typedInto = typing;
    }
    onHeightChanged: Qt.callLater(part)
    // The tablet was turned: how large it goes is another matter then.
    onWidthChanged: {
        size = 1;
        gain = least * least;
        tried = 0;
        isNew = blocks.length > 0;
        isLaidOut = false;
    }

    DragHandler {
        // How far it went. The handler's own number is zero again as it ends.
        property vector2d by

        target: null
        onTranslationChanged: by = activeTranslation
        onActiveChanged: {
            if (active) {
                by = Qt.vector2d(0, 0);
                return;
            }
            const far = Math.abs(by.x) > Math.abs(by.y) ? by.x : by.y;
            if (Math.abs(far) > 80)
                root.turn(far < 0 ? 1 : -1);
        }
    }

    // A page ends where the next one begins, so nothing of that one is seen here.
    Item {
        id: seen
        width: parent.width
        height: Math.min(parent.height, ((root.begins[root.page + 1] ?? Infinity) - (root.begins[root.page] ?? 0)) * root.size)
        clip: true

        Column {
            id: column
            width: parent.width / root.size
            y: -(root.begins[root.page] ?? 0) * root.size
            scale: root.size
            transformOrigin: Item.TopLeft
            onPositioningComplete: {
                root.isLaidOut = true;
                Qt.callLater(root.part);
            }

            Repeater {
                id: rows
                model: root.blocks

                Loader {
                    id: slot
                    required property var modelData
                    readonly property var block: modelData
                    width: column.width
                    sourceComponent: ({
                        text: text, heading: heading, entry: entry, field: field, line: line,
                        choice: choice, grid: grid, hours: hours, switch: toggle, row: row, button: button
                    })[block.kind]
                }
            }
        }
    }

    // This display keeps what stood there before.
    Rectangle {
        anchors { left: parent.left; right: parent.right; top: seen.bottom; bottom: parent.bottom }
    }

    // It is drawn once, and not in every size that is tried.
    Rectangle {
        anchors.fill: parent
        visible: root.isNew
    }

    Component {
        id: text
        Words {
            text: parent.block.text
            wrapMode: Text.Wrap
            topPadding: 8
            bottomPadding: 12
        }
    }

    Component {
        id: heading
        Heading {
            block: parent.block
            onTapped: act => root.tapped(act)
        }
    }

    Component {
        id: entry
        Entry {
            entry: parent.block
            onTapped: act => root.tapped(act)
        }
    }

    Component {
        id: field
        Field {
            block: parent.block
            typed: root.typed
            isTyping: root.typing === parent.block.id
            onTypingIn: root.typingIn(parent.block.id)
            onDone: {
                if (parent.block.act)
                    root.tapped(parent.block.act);
                else
                    root.typingIn("");
            }
        }
    }

    Component {
        id: line
        Line {
            block: parent.block
            onTapped: act => root.tapped(act)
        }
    }

    Component {
        id: grid
        Cells {
            block: parent.block
            onTapped: act => root.tapped(act)
        }
    }

    Component {
        id: hours
        Hours {
            block: parent.block
            // What is left of the page. It is the last there is.
            height: Math.max(needed, root.whole / root.size - parent.y)
            onTapped: act => root.tapped(act)
        }
    }

    Component {
        id: choice
        Choice {
            block: parent.block
            onTapped: act => root.tapped(act)
        }
    }

    Component {
        id: toggle
        Option {
            text: parent.block.text
            taken: parent.block.on
            isRound: false
            onTapped: root.tapped(parent.block.act)
        }
    }

    Component {
        id: row
        Rectangle {
            implicitHeight: Math.max(76, line.implicitHeight + 24)
            color: tap.pressed ? "#dddddd" : "white"

            Words {
                id: line
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
                text: parent.parent.block.text
                wrapMode: Text.Wrap
            }
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: 2
                color: "#808080"
            }
            TapHandler {
                id: tap
                onTapped: root.tapped(parent.parent.block.act)
            }
        }
    }

    Component {
        id: button
        Item {
            implicitHeight: 100

            Push {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(parent.width, implicitWidth)
                text: parent.parent.block.text
                onTapped: root.tapped(parent.parent.block.act)
            }
        }
    }
}
