import QtQuick
Item {
    width: parent.width
    implicitHeight: board.u(46)
    Rectangle {
        width: parent.width
        height: 1
        anchors.verticalCenter: parent.verticalCenter
        color: board.line
    }
}
