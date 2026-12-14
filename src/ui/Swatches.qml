import QtQuick
import QtQuick.Templates as T

Row {
    id: swatches
    property string field: ""
    property int selected: board.m[field] ?? 0
    property var colors: [0x86e5c5,0x8dabff,0xd5a7fc,0xff8abd,0xff7676,0xffb58c,0xffdc76,0xc2ea80,0xf5f5f5]
    signal pick(int rgb)
    onPick: rgb => { if (field) board.edit(field,rgb) }
    width: parent.width
    spacing: board.u(6)
    Repeater {
        model: swatches.colors
        T.AbstractButton {
            required property int index
            required property var modelData
            width: (swatches.width - (swatches.colors.length - 1) * swatches.spacing) / swatches.colors.length
            height: Math.min(board.u(28), width)
            hoverEnabled: true
            focusPolicy: Qt.StrongFocus
            Accessible.name: board.color(modelData)
            Accessible.checked: swatches.selected === modelData
            HoverHandler { cursorShape: Qt.PointingHandCursor }
            background: Rectangle {
                color: "transparent"
                border.width: 1
                border.color: parent.hovered || parent.visualFocus || swatches.selected === parent.modelData ?
                    theme.foreground : board.line
            }
            contentItem: Item {
                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 4
                    color: board.color(parent.parent.modelData)
                }
            }
            onClicked: swatches.pick(modelData)
        }
    }
}
