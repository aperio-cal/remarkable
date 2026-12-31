// To the one before or after. Drawn, as no font of the tablet has such an arrow.

import QtQuick

Canvas {
    property bool isBack: false

    width: 40
    height: 40
    onPaint: {
        const pen = getContext("2d");
        const x = isBack ? [28, 12] : [12, 28];
        pen.reset();
        pen.lineWidth = 5;
        pen.moveTo(x[0], 4);
        pen.lineTo(x[1], 20);
        pen.lineTo(x[0], 36);
        pen.stroke();
    }
}
