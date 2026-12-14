import QtQuick
import QtQuick.Controls

Column {
    id: editor
    objectName: "assignment"
    width: parent.width
    readonly property var binding: board.cfg.knobs?.[board.selected] ?? ({})
    readonly property var sources: binding.targets ?? []
    readonly property var choices: board.s.choices ?? []
    function add(o) {
        let targets = []
        if (o.kind === "app") {
            targets = sources.filter(t => t.startsWith("app:") && t !== o.key)
            if (!sources.includes(o.key)) targets.push(o.key)
        } else if (!sources.includes(o.key)) targets = [o.key]
        board.send({op:"bind",knob:board.selected,targets:targets})
    }
    function saveName() {
        const label = title.text.trim()
        if (label !== (binding.name ?? "")) board.send({op:"rename",knob:board.selected,name:label})
    }
    function sorted(list) {
        return list.sort((a,b) => {
            if (a.live !== b.live) return a.live ? -1 : 1
            return a.label.localeCompare(b.label)
        })
    }
    component Choice: LinkRow {
        required property var modelData
        text: board.name(modelData)
        chosen: editor.sources.includes(modelData.key)
        mark: chosen ? "check" : ""
        value: !modelData.live ? strings.t("Idle") : modelData.muted ? strings.t("Muted") : modelData.level + "%"
        valueColor: board.dim
        subtle: !modelData.live
        objectName: "bind-" + modelData.key
        onClicked: editor.add(modelData)
    }
    Caption { text: strings.t("Display name") }
    TextField {
        id: title
        objectName: "knobName"
        width: parent.width
        height: board.u(33)
        maximumLength: 24
        text: editor.binding.name ?? ""
        font.family: "monospace"
        font.pixelSize: theme.font.body
        color: theme.foreground
        padding: board.u(8)
        background: Rectangle {
            border.color: title.activeFocus ? theme.foreground : board.dim
            border.width: 1
            color: "transparent"
        }
        Ink {
            anchors.fill: parent
            anchors.leftMargin: title.padding
            text: strings.t("Use source name")
            visible: title.text === "" && !title.activeFocus
            color: board.dim
        }
        onActiveFocusChanged: board.editing = activeFocus
        onEditingFinished: editor.saveName()
        onAccepted: board.forceActiveFocus(Qt.OtherFocusReason)
        Keys.onEscapePressed: { text = editor.binding.name ?? ""; board.forceActiveFocus(Qt.OtherFocusReason) }
    }
    Item { width: 1; height: board.u(11) }
    Swatches {
        selected: editor.binding.color ?? 0
        onPick: rgb => board.send({op:"color",knob:board.selected,color:rgb})
    }
    Rule {}
    Caption { text: strings.t("Devices") }
    Repeater {
        model: ["output","input","beacn-mic","beacn-phones","monitor"].map(k => board.option(k))
            .concat(editor.choices.filter(o => o.key.startsWith("device:")))
        Choice {
            text: modelData.key === "output" ? strings.t("Default output") :
                  modelData.key === "input" ? strings.t("Default input") : board.name(modelData)
        }
    }
    Rule {}
    Caption { text: strings.t("Applications") }
    Repeater {
        model: editor.sorted(editor.choices.filter(o => o.kind === "app"))
        Choice {}
    }
    Ink {
        width: parent.width
        text: strings.t("Select several apps to group them. Start playback to make an app appear.")
        color: board.dim
        font.pixelSize: theme.font.small
        wrapMode: Text.Wrap
        topPadding: board.u(6)
    }
    Rule {}
    Caption { text: strings.t("App groups") }
    Repeater { model: editor.choices.filter(o => o.kind === "group"); Choice {} }
    Item { width: 1; height: board.u(16) }
    ActionButton {
        width: parent.width
        text: strings.t("Reset this knob")
        onClicked: {
            title.text = ""
            board.send({op:"reset",knob:board.selected})
        }
    }
}
