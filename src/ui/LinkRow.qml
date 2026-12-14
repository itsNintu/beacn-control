import QtQuick
import QtQuick.Templates as T

T.AbstractButton {
    id: row
    property string value: ""
    property string mark: "chevron-right"
    property string field: ""
    property bool toggled: field !== ""
    property bool on: !!board.m[field]
    property bool subtle: false
    property bool chosen: false
    property color valueColor: theme.foreground
    width: parent.width
    implicitHeight: board.u(29)
    focusPolicy: Qt.StrongFocus
    hoverEnabled: true
    enabled: !field || board.has(field)
    opacity: enabled ? 1 : 0.52
    Accessible.name: text + (value ? " " + value : "")
    Accessible.role: toggled ? Accessible.CheckBox : Accessible.Button
    Accessible.checked: toggled ? on : chosen
    onClicked: if (field) board.edit(field, on ? 0 : 1)
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    background: Rectangle {
        color: Qt.alpha(theme.foreground, row.down ? 0.16 : row.hovered || row.visualFocus ? 0.07 : 0)
        border.width: row.visualFocus ? 1 : 0
        border.color: theme.foreground
        radius: Math.min(theme.radius, 3)
    }
    contentItem: Item {
        Ink {
            anchors.left: parent.left
            anchors.right: reading.left
            anchors.rightMargin: board.u(6)
            height: parent.height
            text: row.text
            color: row.subtle && !row.chosen ? board.dim : theme.foreground
        }
        Ink {
            id: reading
            anchors.right: tail.left
            anchors.rightMargin: tail.width ? board.u(8) : 0
            height: parent.height
            width: Math.min(implicitWidth, parent.width * 0.56)
            text: row.value
            color: row.valueColor
        }
        Item {
            id: tail
            anchors.right: parent.right
            width: row.toggled ? board.u(28) : row.mark ? board.u(14) : 0
            height: parent.height
            Glyph {
                anchors.centerIn: parent
                width: parent.width
                height: width
                name: row.toggled ? "" : board.rtl && row.mark === "chevron-right" ? "chevron-left" : row.mark
                ink: row.chosen ? theme.foreground : board.dim
            }
            Rectangle {
                visible: row.toggled
                anchors.centerIn: parent
                width: parent.width
                height: board.u(15)
                color: Qt.alpha(theme.foreground, row.on ? 0.22 : 0.04)
                border.color: Qt.alpha(theme.foreground, row.on ? 0 : 0.32)
                border.width: 1
                Rectangle {
                    width: parent.height - board.u(4)
                    height: width
                    y: board.u(2)
                    x: row.on !== board.rtl ? parent.width - width - y : y
                    color: Qt.alpha(theme.foreground, row.on ? 1 : 0.68)
                }
            }
        }
    }
}
