import QtQuick
import QtQuick.Controls

Column {
    id: light
    objectName: "lightingPage"
    width: parent.width
    component ColorField: Column {
        id: choice
        required property string label
        required property string field
        width: parent.width
        property string hex: board.color(board.m[field] ?? 0).toUpperCase()
        Item {
            width: parent.width
            height: board.u(35)
            Ink {
                height: parent.height
                width: parent.width - board.u(108)
                color: board.dim
                text: choice.label
            }
            Rectangle {
                width: board.u(12)
                height: width
                color: choice.hex
                anchors.right: code.left
                anchors.rightMargin: board.u(6)
                anchors.verticalCenter: parent.verticalCenter
                border.color: board.line
            }
            TextField {
                id: code
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: board.u(71)
                height: board.u(25)
                text: choice.hex
                maximumLength: 7
                padding: board.u(4)
                font.family: "monospace"
                font.pixelSize: theme.font.small
                color: theme.foreground
                horizontalAlignment: TextInput.AlignRight
                selectByMouse: true
                background: Rectangle { color: "transparent"; border.color: code.activeFocus ? board.dim : board.line }
                onActiveFocusChanged: board.editing = activeFocus
                onEditingFinished: {
                    if (/^#?[a-f0-9]{6}$/i.test(text)) board.edit(choice.field, parseInt(text.replace("#",""),16))
                    text = Qt.binding(() => choice.hex)
                }
                onAccepted: board.forceActiveFocus(Qt.OtherFocusReason)
                Keys.onEscapePressed: { text = choice.hex; board.forceActiveFocus(Qt.OtherFocusReason) }
            }
        }
        Swatches { field: choice.field }
    }
    Parameter { label: strings.t("Brightness"); field: "brightness" }
    Caption { text: strings.t("Pattern") }
    Options {
        id: pattern
        field: "light"
        values: [0,1,2,5,6,7,10,11]
        options: [strings.t("Solid"),strings.t("Spectrum"),strings.t("Gradient"),strings.t("Reactive ring"),
                  strings.t("Meter up"),strings.t("Meter down"),strings.t("Sparkle"),strings.t("Sparkle meter")]
    }
    Ink {
        width: parent.width
        topPadding: board.u(8)
        color: board.dim
        font.pixelSize: theme.font.small
        wrapMode: Text.Wrap
        visible: !pattern.values.includes(board.m.light)
        text: strings.t("Current pattern %1 is stored on the mic. Choosing a pattern replaces it.").arg(board.m.light ?? "")
    }
    Item { width: 1; height: board.u(8) }
    ColorField { field: "color"; label: strings.t("Primary color") }
    ColorField { field: "color2"; label: strings.t("Second color"); visible: board.m.light !== 0 }
    Item { width: 1; height: board.u(14) }
    Parameter { label: strings.t("Speed"); field: "speed"; minimum: -10; maximum: 10; suffix: ""; visible: board.m.light !== 0 }
    Column {
        width: parent.width
        visible: [5,6,7,11].includes(board.m.light)
        Caption { text: strings.t("Meter source") }
        Segments { field: "meterSource"; options: [strings.t("Microphone"),strings.t("Headphones")] }
        Item { width: 1; height: board.u(12) }
        Parameter { label: strings.t("Sensitivity"); field: "meterSensitivity"; maximum: 10; step: 0.1; suffix: "" }
    }
    Rule {}
    Caption { text: strings.t("While muted") }
    Segments { field: "muteLight"; options: [strings.t("Unchanged"),strings.t("Solid"),strings.t("Off")] }
    ColorField { field: "muteColor"; label: strings.t("Mute color"); visible: board.m.muteLight === 1 }
    Rule {}
    Caption { text: strings.t("During sleep") }
    Segments { field: "sleepLight"; options: [strings.t("Unchanged"),strings.t("Off"),strings.t("Dim")] }
    Item { width: 1; height: board.u(12) }
    Parameter { label: strings.t("Brightness"); field: "sleepBrightness"; visible: board.m.sleepLight === 2 }
}
