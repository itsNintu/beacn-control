import QtQuick

Column {
    width: parent.width
    Repeater {
        model: [
            [strings.t("Mute or unmute a knob"), "1 – 4"],
            [strings.t("Assign a knob"), "Ctrl + 1 – 4"],
            [strings.t("Mute BEACN Mic"), "M"],
            [strings.t("Voice processing"), "V"],
            [strings.t("Microphone EQ"), "E"],
            [strings.t("Headphones"), "H"],
            [strings.t("Light ring"), "L"],
            [strings.t("Audio & display"), "D"],
            [strings.t("Read device settings"), "R"],
            [strings.t("Back"), "Esc"],
            [strings.t("Close"), "Q"]
        ]
        LinkRow {
            required property var modelData
            text: modelData[0]
            value: modelData[1]
            mark: ""
            subtle: true
            enabled: false
            opacity: 1
        }
    }
    Rule {}
    Ink {
        width: parent.width
        wrapMode: Text.Wrap
        text: strings.t("Press a knob to mute. Hold it to switch between your chosen outputs. Click its label to change the assignment.")
        color: board.dim
    }
}
