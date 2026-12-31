// One of several, or any number of them, beside each other as far as there is room.

import QtQuick

Item {
    id: root

    property var block

    // What all of them take beside each other.
    readonly property real needed: block.options.reduce(
        (sum, option) => sum + metrics.advanceWidth(option.text) + (option.color ? 132 : 76) + options.spacing, 0
    )
    // Beside their name, unless there is a line less without it.
    readonly property bool isBeside: name.text !== "" && (needed <= width - name.room || needed > width)
    // So many are looked through: they stand in columns.
    readonly property int columns: {
        if (block.options.length < 8)
            return 0;
        const widths = block.options.map(option => metrics.advanceWidth(option.text));
        return Math.max(1, Math.floor(options.width / (Math.max(...widths) + (block.options[0].color ? 132 : 100))));
    }

    signal tapped(var act)

    implicitHeight: Math.max(options.y + options.height, isBeside ? name.height : 0) + 4

    FontMetrics {
        id: metrics
        font { pixelSize: 34; bold: true }
    }

    Named {
        id: name
        y: root.isBeside ? (76 - Math.min(76, height)) / 2 : 8
        width: root.isBeside ? room : root.width
        text: root.block.label
    }
    Flow {
        id: options
        x: root.isBeside ? name.room : 0
        y: root.isBeside || name.text === "" ? 0 : name.y + name.height
        width: root.width - x
        spacing: 4

        Repeater {
            model: root.block.options

            Option {
                required property var modelData
                width: root.columns > 0 ? Math.floor(options.width / root.columns) - options.spacing : Math.min(options.width, implicitWidth)
                text: modelData.text
                swatch: modelData.color ?? ""
                taken: modelData.taken
                isRound: !root.block.several
                onTapped: root.tapped(modelData.act)
            }
        }
    }
}
