import QtQuick

FocusScope {
    id: track
    property string description: ""
    property real from: 0
    property real to: 100
    property real step: 1
    property real value: 0
    property real local: 0
    property bool continuous: false
    property bool exponential: false
    property bool changed: false
    property color ink: theme.foreground
    readonly property real current: mouse.pressed || settle.running ? local : value
    readonly property real ratio: Math.max(0, Math.min(1, exponential ?
        Math.log(Math.max(current, from) / from) / Math.log(to / from) : (current - from) / (to - from)))
    signal adjust(real amount)
    implicitHeight: board.u(21)
    activeFocusOnTab: true
    Accessible.role: Accessible.Slider
    Accessible.name: description
    Accessible.description: current.toString()
    Accessible.onIncreaseAction: nudge(1)
    Accessible.onDecreaseAction: nudge(-1)

    function snap(n) {
        const rounded = from + step * Math.round((n - from) / step)
        return Math.max(from, Math.min(to, Number(rounded.toFixed(3))))
    }
    function nudge(direction) {
        if (!enabled) return
        local = snap(current + direction * step)
        settle.restart()
        adjust(local)
    }
    function preview(x) {
        let p = Math.max(0, Math.min(1, (x - 1) / Math.max(1, width - 2)))
        if (board.rtl) p = 1 - p
        const next = snap(exponential ? from * Math.pow(to / from, p) : from + p * (to - from))
        if (local === next && changed) return
        local = next
        changed = true
        if (continuous && !throttle.running) throttle.start()
    }
    function submit() {
        throttle.stop()
        if (!changed) return
        changed = false
        settle.restart()
        adjust(local)
    }
    Timer { id: throttle; interval: 26; onTriggered: if (mouse.pressed && track.changed) track.adjust(track.local) }
    Timer { id: settle; interval: 165 }
    Keys.onLeftPressed: nudge(board.rtl ? 1 : -1)
    Keys.onRightPressed: nudge(board.rtl ? -1 : 1)
    Keys.onUpPressed: nudge(1)
    Keys.onDownPressed: nudge(-1)
    Keys.onPressed: event => {
        if (event.key !== Qt.Key_Home && event.key !== Qt.Key_End) return
        local = event.key === Qt.Key_Home ? from : to
        settle.restart()
        adjust(local)
        event.accepted = true
    }
    Rectangle {
        id: rail
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: Math.max(3, board.u(4))
        radius: Math.ceil(height / 2)
        color: Qt.alpha(theme.foreground, track.activeFocus || mouse.containsMouse ? 0.25 : 0.13)
        Rectangle {
            width: Math.round(parent.width * track.ratio)
            height: parent.height
            radius: parent.radius
            x: board.rtl ? parent.width - width : 0
            color: track.ink
        }
        Rectangle {
            visible: track.enabled
            width: Math.max(2, board.u(mouse.pressed ? 3 : 2))
            height: board.u(mouse.containsMouse || track.activeFocus ? 14 : 11)
            anchors.verticalCenter: parent.verticalCenter
            x: Math.round((parent.width - width) * (board.rtl ? 1 - track.ratio : track.ratio))
            color: theme.foreground
        }
    }
    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        preventStealing: true
        cursorShape: Qt.PointingHandCursor
        onPressed: event => { track.forceActiveFocus(Qt.MouseFocusReason); track.preview(event.x) }
        onPositionChanged: event => { if (pressed) track.preview(event.x) }
        onReleased: track.submit()
        onCanceled: { throttle.stop(); track.changed = false; settle.stop() }
        onWheel: event => {
            if (track.activeFocus && event.modifiers & Qt.ControlModifier)
                track.nudge(event.angleDelta.y > 0 ? 1 : -1)
            else event.accepted = false
        }
    }
}
