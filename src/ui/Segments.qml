import QtQuick

Row {
    id: group
    property string field: ""
    property var options: []
    property var values: []
    property real value: board.m[field] ?? 0
    property bool small: false
    property bool proportional: false
    readonly property int units: proportional
        ? options.reduce((sum, label) => sum + label.length + 2, 0) : options.length
    signal picked(real choice)
    onPicked: n => { if (field) board.edit(field, n) }
    width: parent.width
    spacing: board.u(5)
    enabled: !field || board.has(field)
    Repeater {
        model: group.options
        ActionButton {
            required property int index
            required property var modelData
            readonly property real amount: group.values[index] ?? index
            text: modelData
            typeSize: group.small ? theme.font.caption : theme.font.small
            chosen: group.value === amount
            width: (group.width - (group.options.length - 1) * group.spacing)
                   * (group.proportional ? text.length + 2 : 1) / Math.max(1, group.units)
            onClicked: group.picked(amount)
        }
    }
}
