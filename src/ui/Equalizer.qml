import QtQuick
import "Response.js" as Response

Column {
    id: editor
    width: parent.width
    objectName: "eqPage"
    readonly property string bank: "eq." + (board.m.eq ?? 0) + "."
    readonly property string key: bank + board.band + "."
    readonly property var settings: board.m
    readonly property int filterType: settings[key + "type"] ?? 0
    readonly property var filters: {
        const entries = []
        for (let i = 0; i < 9; i++) {
            const prefix = bank + i + "."
            entries.push({type: settings[prefix + "type"] ?? 0, hz: settings[prefix + "hz"] ?? 1000,
                          gain: settings[prefix + "gain"] ?? 0, q: settings[prefix + "q"] ?? 0.7,
                          enabled: !!settings[prefix + "on"]})
        }
        return entries
    }
    readonly property var activeFilters: filters.filter(v => v.enabled && v.type > 0)
        .map(v => Response.filter(v.type,v.hz,v.gain,v.q))
    readonly property color paint: board.readable(0xffb58c)
    Segments {
        field: "eq"
        options: [strings.t("Simple"),strings.t("Advanced")]
    }
    Item { width: 1; height: board.u(17) }
    Item {
        width: parent.width
        height: board.u(174)
        LayoutMirroring.enabled: false
        LayoutMirroring.childrenInherit: true
        Canvas {
            id: graph
            anchors.fill: parent
            anchors.bottomMargin: board.u(22)
            objectName: "curve"
            readonly property var coefficients: editor.activeFilters
            readonly property color plotColor: editor.paint
            readonly property color lines: board.line
            onCoefficientsChanged: requestPaint()
            onPlotColorChanged: requestPaint()
            onLinesChanged: requestPaint()
            function xFor(hz) { return Math.log(hz / 20) / Math.log(1000) * width }
            function yFor(gain) { return Math.max(4, Math.min(height - 4, (0.5 - gain / 30) * height)) }
            onPaint: {
                const ctx = getContext("2d")
                ctx.reset()
                ctx.clearRect(0, 0, width, height)
                ctx.strokeStyle = lines
                ctx.lineWidth = 1
                ctx.beginPath()
                for (const db of [-12,-6,0,6,12]) {
                    const y = Math.floor(yFor(db)) + 0.5
                    ctx.moveTo(0,y); ctx.lineTo(width,y)
                }
                for (const hz of [20,50,100,200,500,1000,2000,5000,10000,20000]) {
                    const x = Math.floor(xFor(hz)) + 0.5
                    ctx.moveTo(x,0); ctx.lineTo(x,height)
                }
                ctx.stroke()
                ctx.beginPath()
                for (let x = 0; x <= width; x++) {
                    const hz = 20 * Math.pow(1000,x / width)
                    const y = yFor(Response.db(hz,coefficients))
                    if (x === 0) ctx.moveTo(x,y)
                    else ctx.lineTo(x,y)
                }
                ctx.lineWidth = board.u(2)
                ctx.strokeStyle = plotColor
                ctx.stroke()
            }
        }
        Repeater {
            model: 9
            Item {
                id: dot
                required property int index
                readonly property var filter: editor.filters[index] ?? ({})
                readonly property bool active: board.band === index
                visible: active || (!!filter.enabled && !!filter.type)
                width: board.u(20)
                height: width
                x: Math.max(0,Math.min(graph.width - width,graph.xFor(filter.hz) - width / 2))
                y: graph.yFor(Response.db(filter.hz,editor.activeFilters)) - height / 2
                z: active ? 2 : 1
                Rectangle {
                    anchors.centerIn: parent
                    width: board.u(dot.active ? 10 : 7)
                    height: width
                    radius: width / 2
                    border.width: board.u(2)
                    border.color: editor.paint
                    color: dot.active ? theme.foreground : theme.background
                }
                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    onClicked: board.band = dot.index
                }
            }
        }
        Repeater {
            model: [20,100,1000,10000,20000]
            Ink {
                required property real modelData
                x: Math.max(0, Math.min(graph.width - width, graph.xFor(modelData) - width / 2))
                anchors.bottom: parent.bottom
                text: modelData >= 1000 ? (modelData / 1000) + "k" : modelData.toString()
                color: board.dim
                font.pixelSize: theme.font.caption
            }
        }
    }
    Item { width: 1; height: board.u(10) }
    Segments {
        objectName: "bandSelector"
        options: ["1","2","3","4","5","6","7","8","9"]
        values: [0,1,2,3,4,5,6,7,8]
        value: board.band
        onPicked: n => board.band = n
    }
    Rule {}
    LinkRow {
        text: strings.t("Band %1").arg(board.band + 1)
        field: editor.key + "on"
    }
    Options {
        columns: 3
        field: editor.key + "type"
        options: [strings.t("Bell"), strings.t("Low shelf"), strings.t("High shelf"),
                  strings.t("Notch"),strings.t("Low pass"),strings.t("High pass")]
        values: [4,5,6,3,1,2]
    }
    Item { width: 1; height: board.u(16) }
    Parameter { field: editor.key + "hz"; label: strings.t("Frequency"); minimum: 20; maximum: 20000; suffix: " Hz"; exponential: true }
    Parameter {
        field: editor.key + "gain"
        label: strings.t("Gain")
        minimum: -12
        maximum: 12
        step: 0.1
        suffix: " dB"
        enabled: editor.filterType >= 4
    }
    Parameter { field: editor.key + "q"; label: strings.t("Bandwidth (Q)"); minimum: 0.1; maximum: 10; step: 0.1; exponential: true; suffix: "" }
}
