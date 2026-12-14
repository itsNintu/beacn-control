import QtQuick

Grid {
    id: grid
    property string field: ""
    property var options: []
    property var values: []
    columns: 2
    width: parent.width
    rowSpacing: board.u(6)
    columnSpacing: board.u(6)
    Repeater {
        model: grid.options
        ActionButton {
            required property var modelData
            required property int index
            readonly property real amount: grid.values[index] ?? index
            text: modelData
            chosen: board.m[grid.field] === amount
            width: (grid.width - (grid.columns - 1) * grid.columnSpacing) / grid.columns
            onClicked: board.edit(grid.field, amount)
        }
    }
}
