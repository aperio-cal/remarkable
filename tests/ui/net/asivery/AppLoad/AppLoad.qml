// Stands in for the loader's: keeps what the interface sends.

import QtQuick

Item {
    property string applicationID
    property var sent: []

    signal messageReceived(int type, string contents)

    function sendMessage(type, contents) {
        sent.push({ type: type, contents: JSON.parse(contents) });
    }

    function terminate() {
    }
}
