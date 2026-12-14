import QtQuick

Column {
    width: parent.width
    objectName: "headphonesPage"
    Parameter { label: strings.t("Headphone level"); field: "headphones"; minimum: -70; maximum: 0; suffix: " dB" }
    Parameter { label: strings.t("Mic monitoring"); field: "monitor"; minimum: -100; maximum: 6; suffix: " dB" }
    LinkRow { text: strings.t("Link levels"); field: "linked" }
    Rule {}
    Caption { text: strings.t("Output mode") }
    Options {
        field: "headphoneType"
        options: [strings.t("Line level"), strings.t("Normal"), strings.t("High impedance"), strings.t("In-ear monitors")]
    }
    Ink {
        width: parent.width
        wrapMode: Text.Wrap
        color: board.dim
        font.pixelSize: theme.font.small
        topPadding: board.u(8)
        text: strings.t("Turn down the headphone level before switching modes.")
    }
    Column {
        width: parent.width
        visible: board.has("hp.low")
        Rule {}
        LinkRow { text: strings.t("Headphone EQ"); field: "hpEq" }
        Repeater {
            model: ["low","mid","high"]
            Column {
                id: band
                required property string modelData
                required property int index
                readonly property string field: "hp." + modelData
                width: parent.width
                LinkRow {
                    text: [strings.t("Bass"),strings.t("Mids"),strings.t("Treble")][band.index]
                    field: band.field + ".on"
                    value: on ? board.format(adjustment.current,1) + " dB" : ""
                }
                Track {
                    id: adjustment
                    description: band.modelData
                    visible: !!board.m[band.field + ".on"]
                    width: parent.width
                    from: -12
                    to: 12
                    step: 0.5
                    value: board.m[band.field] ?? 0
                    onAdjust: n => board.edit(band.field,n)
                }
            }
        }
    }
}
