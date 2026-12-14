import QtQuick

Item {
    id: param
    property string label
    property string field: ""
    property real value: board.m[field] ?? 0
    property real minimum: 0
    property real maximum: 100
    property real step: 1
    property int decimals: step < 0.1 ? 2 : step < 1 ? 1 : 0
    property string suffix: "%"
    property bool exponential: false
    property alias continuous: slider.continuous
    property alias slider: slider
    signal commit(real amount)
    onCommit: value => { if (field) board.edit(field, value) }
    objectName: "control-" + field
    width: parent.width
    implicitHeight: board.u(45)
    enabled: !field || board.has(field)
    opacity: enabled ? 1 : 0.5
    Ink {
        anchors.left: parent.left
        anchors.right: amount.left
        anchors.rightMargin: board.u(8)
        text: param.label
        color: board.dim
        height: board.u(21)
    }
    Ink {
        id: amount
        anchors.right: parent.right
        height: board.u(21)
        text: !param.enabled ? "–" : board.format(slider.current, param.decimals) + param.suffix
    }
    Track {
        id: slider
        objectName: "track-" + param.field
        anchors.top: amount.bottom
        width: parent.width
        description: param.label
        from: param.minimum
        to: param.maximum
        step: param.step
        value: param.value
        exponential: param.exponential
        onAdjust: n => param.commit(n)
    }
}
