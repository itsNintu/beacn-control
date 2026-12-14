import QtQuick

Item {
    id: slot
    required property int number
    readonly property var state: board.s.knobs?.[number] ?? ({})
    readonly property var binding: board.cfg.knobs?.[number] ?? ({})
    readonly property color accent: board.readable(state.color ?? 0xffffff)
    readonly property string title: {
        if (binding.name) return binding.name
        const targets = binding.targets ?? []
        if (targets.length > 1) return strings.t("%1 apps").arg(targets.length)
        if (targets.length === 0) return strings.t("Unassigned")
        return board.name(board.option(targets[0]))
    }
    width: parent.width
    height: board.u(48)
    objectName: "knob-" + number
    ActionButton {
        id: toggle
        objectName: "mute-" + slot.number
        anchors.left: parent.left
        height: board.u(26)
        width: height
        flat: true
        enabled: !!slot.state.live
        hint: slot.state.muted ? strings.t("Unmute") : strings.t("Mute")
        iconName: slot.state.muted ? slot.state.icon === "mic" ? "mic-off" : "volume-x" : (slot.state.icon ?? "")
        ink: slot.state.muted ? board.dim : slot.accent
        glyphSize: board.u(18)
        onClicked: board.mute(slot.number)
    }
    LinkRow {
        id: assign
        objectName: "assign-" + slot.number
        anchors.left: toggle.right
        anchors.leftMargin: board.u(8)
        anchors.right: parent.right
        height: toggle.height
        text: slot.title
        value: !slot.state.live ? strings.t("Idle") : slot.state.muted ? strings.t("Muted") : Math.round(fader.current) + "%"
        valueColor: slot.state.live && !slot.state.muted ? theme.foreground : board.dim
        subtle: !slot.state.live
        onClicked: board.go("Assign", slot.number)
    }
    Track {
        id: fader
        objectName: "knobSlider-" + slot.number
        anchors.left: assign.left
        anchors.right: parent.right
        anchors.top: assign.bottom
        height: board.u(15)
        continuous: slot.binding.targets?.[0] !== "monitor"
        description: slot.title
        value: slot.state.level ?? 0
        enabled: !!slot.state.live
        ink: slot.state.muted ? board.dim : slot.accent
        onAdjust: n => board.send({op:"level",knob:slot.number,value:n})
    }
}
