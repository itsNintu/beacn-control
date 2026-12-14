import QtQuick

Column {
    id: device
    width: parent.width
    objectName: "devicesPage"
    readonly property var outputs: (board.s.choices ?? []).filter(o => o.kind === "output" && o.live)
    readonly property var inputs: (board.s.choices ?? []).filter(o => o.kind === "input" && o.live)
    component Route: LinkRow {
        required property var modelData
        text: board.name(modelData)
        chosen: !!modelData.primary
        mark: chosen ? "check" : ""
        subtle: true
        objectName: "route-" + modelData.key
        onClicked: if (!chosen) board.send({op:"default",key:modelData.key})
    }
    Caption { text: strings.t("Mix display") }
    Segments {
        objectName: "mixLayouts"
        readonly property var keys: ["faders", "dials", "bigType", "focus", "hybrid"]
        options: [strings.t("Faders"), strings.t("Dials"), strings.t("Big type"),
                  strings.t("Focus"), strings.t("Hybrid")]
        proportional: true
        small: width < board.u(360)
        value: keys.indexOf(board.cfg.layout ?? "faders")
        onPicked: n => board.send({op:"layout", value:keys[n]})
    }
    Ink {
        width: parent.width
        visible: board.cfg.layout === "focus" || board.cfg.layout === "hybrid"
        topPadding: board.u(8)
        color: board.dim
        font.pixelSize: theme.font.small
        wrapMode: Text.Wrap
        text: board.cfg.layout === "focus"
              ? strings.t("The last knob you adjust stays in focus.")
              : strings.t("Adjust a knob to enlarge it briefly, then return to dials.")
    }
    Item { width: 1; height: board.u(14) }
    Parameter {
        label: strings.t("Brightness")
        value: board.cfg.brightness ?? 42
        minimum: 1
        onCommit: n => board.send({op:"brightness",value:n})
    }
    Ink { text: strings.t("Dim when idle"); height: board.u(29); color: board.dim }
    Segments {
        options: [strings.t("Never"), "1 min", "3 min", "5 min"]
        values: [0,60,180,300]
        value: board.cfg.dim ?? 180
        onPicked: n => board.send({op:"dim",value:n})
    }
    Item { width: 1; height: board.u(14) }
    Parameter {
        label: strings.t("Volume per step")
        value: board.cfg.step ?? 2
        minimum: 1
        maximum: 10
        onCommit: n => board.send({op:"step",value:n})
    }
    Rule {}
    Caption { text: strings.t("Default output") }
    Repeater { model: device.outputs; Route {} }
    Parameter {
        label: strings.t("Output volume")
        visible: !!board.output.live
        value: board.output.level ?? 0
        continuous: true
        onCommit: n => board.send({op:"sourceLevel",key:"output",value:n})
    }
    LinkRow {
        visible: !!board.output.live
        text: strings.t("Mute output")
        toggled: true
        on: !!board.output.muted
        onClicked: board.send({op:"sourceMute",key:"output"})
    }
    Rule {}
    Caption { text: strings.t("Default input") }
    Repeater { model: device.inputs; Route {} }
    Parameter {
        label: strings.t("Input volume")
        visible: !!board.input.live
        value: board.input.level ?? 0
        continuous: true
        onCommit: n => board.send({op:"sourceLevel",key:"input",value:n})
    }
    LinkRow {
        visible: !!board.input.live
        text: strings.t("Mute input")
        toggled: true
        on: !!board.input.muted
        onClicked: board.send({op:"sourceMute",key:"input"})
    }
    Column {
        width: parent.width
        visible: device.outputs.length > 1
        Rule {}
        Caption { text: strings.t("Hold any knob to switch output") }
        Repeater {
            model: device.outputs.filter(o => !o.primary)
            LinkRow {
                required property var modelData
                text: board.name(modelData)
                chosen: board.cfg.alternate === modelData.key
                mark: chosen ? "check" : ""
                subtle: true
                onClicked: board.send({op:"alternate",key:chosen ? "" : modelData.key})
            }
        }
        ActionButton {
            visible: !!board.cfg.alternate
            width: parent.width
            iconName: "arrows-horizontal"
            text: strings.t("Switch output")
            onClicked: board.send({op:"switch"})
        }
    }
    Rule {}
    LinkRow {
        text: strings.t("Shortcuts")
        onClicked: board.go("Help")
    }
    ActionButton {
        width: parent.width
        text: strings.t("Read device settings")
        iconName: "refresh"
        onClicked: board.send({op:"refresh"})
    }
}
