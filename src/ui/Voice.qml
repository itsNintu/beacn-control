import QtQuick

Column {
    id: voice
    objectName: "voicePage"
    width: parent.width
    component Dynamics: Column {
        id: dyn
        required property string field
        required property string label
        readonly property bool compress: field === "compressor"
        readonly property string key: field + "." + (board.m[field] ?? 0) + "."
        width: parent.width
        LinkRow { text: dyn.label; field: dyn.key + "on" }
        Column {
            visible: !!board.m[dyn.key + "on"]
            width: parent.width
            Item { width: 1; height: board.u(5) }
            Segments { field: dyn.field; options: [strings.t("Simple"), strings.t("Advanced")] }
            Item { width: 1; height: board.u(12) }
            Parameter {
                label: strings.t("Threshold")
                field: dyn.key + "threshold"
                minimum: dyn.compress ? -40 : -90
                maximum: 0
                step: 0.5
                suffix: " dB"
            }
            Parameter { label: strings.t("Ratio"); field: dyn.key + "ratio"; minimum: 1; maximum: dyn.compress ? 16 : 10; step: 0.1; suffix: "∶1" }
            Column {
                width: parent.width
                visible: board.m[dyn.field] === 1
                Parameter { label: strings.t("Attack"); field: dyn.key + "attack"; minimum: 1; maximum: 2000; exponential: true; suffix: " ms" }
                Parameter { label: strings.t("Release"); field: dyn.key + "release"; minimum: 1; maximum: 2000; exponential: true; suffix: " ms" }
                Parameter { label: strings.t("Makeup gain"); visible: dyn.compress; field: dyn.key + "makeup"; maximum: 12; step: 0.5; suffix: " dB" }
            }
        }
    }
    Parameter { label: strings.t("Output gain"); field: "outputGain"; maximum: 12; step: 0.5; suffix: " dB" }
    Rule {}
    LinkRow { text: strings.t("Noise suppression"); field: "noise" }
    Column {
        width: parent.width
        visible: !!board.m.noise
        Item { width: 1; height: board.u(5) }
        Segments {
            field: "noiseStyle"
            options: [strings.t("Instant"),strings.t("Adaptive"),strings.t("Snapshot")]
        }
        Item { width: 1; height: board.u(12) }
        Parameter { label: strings.t("Amount"); field: "noiseAmount" }
        Parameter { label: strings.t("Sensitivity"); field: "noiseSensitivity"; minimum: -120; maximum: -60; suffix: " dB" }
        Parameter { label: strings.t("Adaptation time"); field: "noiseAdapt"; minimum: 100; maximum: 5000; step: 50; suffix: " ms"; visible: board.m.noiseStyle === 1 }
    }
    Rule {}
    Dynamics { label: strings.t("Expander"); field: "expander" }
    Rule {}
    Dynamics { label: strings.t("Compressor"); field: "compressor" }
    Rule {}
    LinkRow { text: strings.t("De-esser"); field: "deEss" }
    Parameter { label: strings.t("Amount"); field: "deEssAmount"; visible: !!board.m.deEss }
    Rule {}
    LinkRow { text: strings.t("Exciter"); field: "excite" }
    Parameter { label: strings.t("Amount"); field: "exciteAmount"; visible: !!board.m.excite }
    Parameter { label: strings.t("Frequency"); field: "exciteFrequency"; minimum: 600; maximum: 5000; step: 10; suffix: " Hz"; visible: !!board.m.excite }
    Rule {}
    LinkRow { text: strings.t("Bass enhancement"); field: "bass" }
    Column {
        visible: !!board.m.bass
        width: parent.width
        Item { width: 1; height: board.u(6) }
        Segments { field: "bassPreset"; options: ["1","2","3","4"] }
        Item { width: 1; height: board.u(12) }
        Parameter { label: strings.t("Amount"); field: "bassAmount"; maximum: 10; suffix: "" }
    }
}
