// Days beside each other, and their hours one below the other.

import QtQuick

Item {
    id: root

    property var block
    readonly property real wide: (width - grid.x) / block.days.length
    readonly property bool isNarrow: wide < 150
    // How high one is that stands outside of the hours.
    readonly property int high: isNarrow ? 60 : 34
    // Lower than this the hours could not be read.
    readonly property real needed: grid.y + 560 + below
    readonly property real below: most("below") * high + 8

    signal tapped(var act)

    // How many stand above each other there at most.
    function most(where) {
        return block.days.reduce((most, day) => Math.max(most, day[where].length), 0);
    }

    // The days. One alone is named by the title.
    Row {
        id: names
        x: grid.x
        height: visible ? 52 : 0
        visible: root.block.days.length > 1

        Repeater {
            model: root.block.days

            Item {
                required property var modelData
                width: root.wide
                height: names.height

                Rectangle {
                    anchors { fill: parent; margins: 4 }
                    radius: 8
                    color: parent.modelData.is_today ? "black" : (tap.pressed ? "#dddddd" : "white")
                }
                Words {
                    anchors.centerIn: parent
                    text: parent.modelData.text
                    color: parent.modelData.is_today ? "white" : "black"
                    font { pixelSize: 28; bold: true }
                }
                TapHandler {
                    id: tap
                    onTapped: root.tapped(parent.modelData.act)
                }
            }
        }
    }

    Item {
        id: grid
        x: 76
        y: names.height + root.most("above") * root.high + 8
        width: parent.width - x
        height: parent.height - y - root.below

        Repeater {
            model: root.block.hours

            Rectangle {
                required property var modelData
                y: modelData.at * grid.height
                width: grid.width
                height: 2
                color: "#a0a0a0"

                Words {
                    anchors { right: parent.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    text: parent.modelData.text
                    font.pixelSize: 24
                }
            }
        }
    }

    Repeater {
        model: root.block.days

        Item {
            id: day
            required property var modelData
            required property int index
            x: grid.x + index * root.wide
            y: names.height
            width: root.wide
            height: root.height - y

            Rectangle {
                width: 2
                height: parent.height
                color: "#a0a0a0"
            }
            Repeater {
                model: day.modelData.above

                Chip {
                    required property var modelData
                    required property int index
                    x: 3
                    y: index * root.high
                    width: root.wide - 4
                    height: root.high - 2
                    entry: modelData
                    isWide: !root.isNarrow
                }
            }
            Repeater {
                model: day.modelData.within

                Chip {
                    required property var modelData
                    x: 3 + modelData.column * width
                    y: grid.y - day.y + modelData.top * grid.height
                    width: (root.wide - 4) / modelData.columns
                    height: modelData.height * grid.height - 1
                    entry: modelData.entry
                    isWide: !root.isNarrow
                    // Where it stands says it too.
                    saysWhen: isWide || height > 110
                    saysEnd: root.block.days.length === 1
                }
            }
            Repeater {
                model: day.modelData.below

                Chip {
                    required property var modelData
                    required property int index
                    x: 3
                    y: grid.y - day.y + grid.height + 8 + index * root.high
                    width: root.wide - 4
                    height: root.high - 2
                    entry: modelData
                    isWide: !root.isNarrow
                }
            }
        }
    }

    component Chip: Rectangle {
        id: chip

        property var entry
        property bool isWide
        property bool saysWhen: true
        // Until when.
        property bool saysEnd: false

        radius: 4
        color: press.pressed ? "#dddddd" : "white"
        border { width: entry.color ? 1 : 0; color: "#606060" }

        Rectangle {
            id: stripe
            anchors { left: parent.left; top: parent.top; bottom: parent.bottom; margins: 1 }
            width: 8
            color: chip.entry.color ?? "white"
            // A pale one is seen as well.
            border { width: chip.entry.color ? 1 : 0; color: "#606060" }
        }
        Mark {
            id: mark
            anchors { left: stripe.right; leftMargin: 4; top: parent.top; topMargin: 5 }
            transformOrigin: Item.TopLeft
            scale: 0.6
            // Between others there is only room for what it is called.
            progress: chip.width < 90 ? "" : (chip.entry.state ?? "")
        }
        Words {
            id: title
            readonly property string when: [chip.entry.from, chip.saysEnd ? chip.entry.to : ""].filter(it => it).join("–")
            anchors {
                fill: parent
                leftMargin: mark.visible ? 40 : 14; rightMargin: 2
            }
            text: [chip.saysWhen ? when : "", chip.entry.title].filter(it => it).join(" ")
                // The calendar among it: its colour alone does not tell everybody.
                + (chip.isWide ? chip.entry.detail : []).map(it => " · " + it).join("")
            // One line has room in the lowest of them.
            font {
                pixelSize: Math.max(12, Math.min(root.block.days.length === 1 ? 24 : 21, chip.height * 0.75))
                strikeout: chip.entry.is_off
            }
            lineHeight: 0.9
            wrapMode: Text.Wrap
            elide: Text.ElideRight
            verticalAlignment: height < 50 ? Text.AlignVCenter : Text.AlignTop
        }
        TapHandler {
            id: press
            enabled: !!chip.entry.act
            onTapped: root.tapped(chip.entry.act)
        }
    }
}
