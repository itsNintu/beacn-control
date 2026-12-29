import QtQuick

Column {
    id: overview
    width: parent.width
    objectName: "overview"
    readonly property var source: board.micSource
    readonly property bool micOnline: !!board.s.mic
    readonly property int activeEffects: ["noise", "deEss", "excite", "bass",
        "expander." + board.m.expander + ".on", "compressor." + board.m.compressor + ".on"]
        .filter(key => !!board.m[key]).length
    Item {
        width: parent.width
        height: board.u(46)
        Glyph {
            id: mixLogo
            anchors.left: parent.left
            width: board.u(26)
            height: width
            y: board.u(3)
            name: "sliders-vertical"
        }
        Column {
            anchors.left: mixLogo.right
            anchors.leftMargin: board.u(9)
            anchors.right: devices.left
            spacing: board.u(2)
            Ink { width: parent.width; text: "BEACN Mix"; font.bold: true; font.pixelSize: theme.font.title }
            Ink {
                width: parent.width
                text: board.s.demo ? strings.t("Demo mode") : board.s.mix ? "USB  ·  " + board.s.mix : strings.t("Disconnected")
                font.pixelSize: theme.font.caption
                font.capitalization: Font.AllUppercase
                font.letterSpacing: board.rtl ? 0 : 1
                color: board.dim
            }
        }
        ActionButton {
            id: devices
            objectName: "devices"
            anchors.right: parent.right
            flat: true
            hint: strings.t("Audio & display")
            glyphSize: board.u(20)
            iconName: "settings-2"
            onClicked: board.go("Device")
        }
    }
    Repeater {
        model: 4
        Knob { required property int index; number: index }
    }
    Ink {
        width: parent.width
        text: board.s.mixError || board.s.audioError || ""
        visible: !!text
        wrapMode: Text.Wrap
        font.pixelSize: theme.font.small
    }
    Rule {}
    Item {
        width: parent.width
        height: board.u(47)
        ActionButton {
            id: micLogo
            objectName: "micMute"
            hint: overview.source.muted ? strings.t("Unmute") : strings.t("Mute")
            anchors.left: parent.left
            width: board.u(26)
            height: board.u(32)
            flat: true
            glyphSize: board.u(23)
            iconName: overview.source.muted ? "mic-off" : "mic"
            ink: overview.source.muted ? board.dim : theme.foreground
            enabled: !!overview.source.live
            onClicked: board.muteSource("beacn-mic", overview.source)
        }
        Column {
            anchors.left: micLogo.right
            anchors.leftMargin: board.u(9)
            anchors.right: makeDefault.left
            spacing: board.u(2)
            Ink { width: parent.width; text: "BEACN Mic"; font.bold: true; font.pixelSize: theme.font.title }
            Ink {
                width: parent.width
                text: !overview.micOnline ? strings.t("Disconnected") : overview.source.muted ?
                    strings.t("Muted") : "USB  ·  " + board.s.mic
                font.pixelSize: theme.font.caption
                font.capitalization: Font.AllUppercase
                font.letterSpacing: board.rtl ? 0 : 1
                color: board.dim
            }
        }
        ActionButton {
            id: makeDefault
            objectName: "micDefault"
            anchors.right: parent.right
            visible: !!overview.source.live
            text: overview.source.primary ? strings.t("Default input") : strings.t("Use as input")
            iconName: overview.source.primary ? "check" : ""
            flat: !!overview.source.primary
            onClicked: if (overview.source.primary) board.go("Device")
                       else board.send({op:"default",key:"beacn-mic"})
        }
    }
    Ink {
        width: parent.width
        visible: !overview.micOnline
        text: board.s.micError || strings.t("Connect a BEACN Mic over USB to adjust its sound.")
        wrapMode: Text.Wrap
        color: board.dim
    }
    Column {
        width: parent.width
        visible: overview.micOnline
        Parameter { label: strings.t("Mic gain"); field: "gain"; minimum: 3; maximum: 20; suffix: " dB" }
        Parameter { label: strings.t("Mic monitoring"); field: "monitor"; minimum: -100; maximum: 6; suffix: " dB" }
        LinkRow { objectName: "noise"; text: strings.t("Noise suppression"); field: "noise"; value: on ? Math.round(noiseSlider.current) + "%" : "" }
        Track {
            id: noiseSlider
            width: parent.width
            visible: !!board.m.noise
            value: board.m.noiseAmount ?? 0
            description: strings.t("Noise suppression")
            onAdjust: n => board.edit("noiseAmount",n)
        }
        Rule {}
        LinkRow {
            text: strings.t("Voice processing")
            value: strings.t("%1 active").arg(overview.activeEffects)
            objectName: "voice"
            onClicked: board.go("Voice")
        }
        LinkRow {
            text: strings.t("Microphone EQ")
            value: board.m.eq ? strings.t("Advanced") : strings.t("Simple")
            objectName: "eq"
            onClicked: board.go("Equalizer")
        }
        LinkRow {
            text: strings.t("Headphones")
            value: board.format(board.m.headphones ?? 0, 0) + " dB"
            objectName: "phones"
            onClicked: board.go("Headphones")
        }
        LinkRow {
            text: strings.t("Light ring")
            value: (board.m.brightness ?? 0) + "%"
            objectName: "lights"
            onClicked: board.go("Lighting")
        }
    }
}
