// How far a task is, in the box before it: empty, half full, ticked, crossed out.

import QtQuick

Canvas {
    // As the core calls it; nothing for an appointment.
    property string progress

    width: visible ? 36 : 0
    height: 36
    visible: progress !== ""
    onProgressChanged: requestPaint()
    onPaint: {
        const pen = getContext("2d");
        pen.reset();
        pen.lineWidth = 3;
        pen.strokeRect(2, 2, 32, 32);
        if (progress === "in_progress")
            pen.fillRect(2, 18, 32, 16);
        pen.lineWidth = 4;
        if (progress === "completed") {
            pen.moveTo(8, 18);
            pen.lineTo(15, 26);
            pen.lineTo(28, 9);
        } else if (progress === "cancelled") {
            pen.moveTo(9, 9);
            pen.lineTo(27, 27);
            pen.moveTo(27, 9);
            pen.lineTo(9, 27);
        }
        pen.stroke();
    }
}
