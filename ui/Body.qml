// The blocks of a screen, one below the other and in pages: scrolling smears on this display.

import QtQuick

Item {
    id: root

    property var blocks: []
    property var typed
    property string typing
    property int page: 0
    // Where each page begins. None begins within a block, unless that is longer than a page.
    property var begins: [0]
    readonly property int pageCount: begins.length
    // Whether the blocks have their places. New ones all lie at the top at first.
    property bool isLaidOut: false

    signal tapped(var act)
    signal typingIn(string id)

    function turn(by) {
        page = Math.max(0, Math.min(pageCount - 1, page + by));
    }

    // Whether `above` is the heading of `below`, or of what that one names.
    function names(above, below) {
        return above.kind === "heading" && (below.kind !== "heading" || above.depth < below.depth);
    }

    function part() {
        if (!isLaidOut)
            return;
        const all = [0];
        for (let n = 0; n < rows.count; n++) {
            const row = rows.itemAt(n);
            if (row === null)
                return;
            const begin = all[all.length - 1];
            if (row.y > begin && row.y + row.height > begin + height) {
                // What names it goes along to the next page.
                let first = n;
                while (first > 0 && names(blocks[first - 1], blocks[first]))
                    first--;
                const above = rows.itemAt(first);
                all.push(above.y > begin ? above.y : row.y);
            }
            while (row.y + row.height > all[all.length - 1] + height && height > 0)
                all.push(all[all.length - 1] + height);
        }
        begins = all;
        page = Math.min(page, all.length - 1);
        // The keyboard takes room. The field it writes into stays in sight.
        const written = blocks.findIndex(block => block.kind === "field" && block.id === typing);
        if (written >= 0)
            page = all.filter(begin => begin <= rows.itemAt(written).y).length - 1;
    }

    onBlocksChanged: isLaidOut = false
    onHeightChanged: Qt.callLater(part)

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
        width: parent.width
        height: Math.min(parent.height, (root.begins[root.page + 1] ?? Infinity) - (root.begins[root.page] ?? 0))
        clip: true

        Column {
            id: column
            width: parent.width
            y: -(root.begins[root.page] ?? 0)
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
                        choice: choice, grid: grid, switch: toggle, row: row, button: button
                    })[block.kind]
                }
            }
        }
    }

    Component {
        id: text
        Text {
            text: parent.block.text
            font.pixelSize: 34
            wrapMode: Text.Wrap
            bottomPadding: 28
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
            implicitHeight: Math.max(96, line.implicitHeight + 40)
            color: tap.pressed ? "#dddddd" : "white"

            Text {
                id: line
                anchors { left: parent.left; right: parent.right; verticalCenter: parent.verticalCenter }
                text: parent.parent.block.text
                font.pixelSize: 34
                wrapMode: Text.Wrap
            }
            Rectangle {
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
                height: 1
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
            implicitHeight: 132

            Rectangle {
                anchors.verticalCenter: parent.verticalCenter
                width: Math.min(parent.width, label.implicitWidth + 80)
                height: 96
                radius: 12
                border { width: 3; color: "black" }
                color: tap.pressed ? "#dddddd" : "white"

                Text {
                    id: label
                    anchors.fill: parent
                    text: parent.parent.parent.block.text
                    font.pixelSize: 34
                    elide: Text.ElideRight
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                TapHandler {
                    id: tap
                    onTapped: root.tapped(parent.parent.parent.block.act)
                }
            }
        }
    }
}
