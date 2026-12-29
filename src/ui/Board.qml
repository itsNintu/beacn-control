import QtQuick
import QtQuick.Controls

// Both hosts supply theme, strings and backend. Navigation stays inside
// this item so every editor also fits the Omarchy popup.
FocusScope {
    id: board
    property bool dropdown: false
    property bool engaged: true
    property string page: "Overview"
    property int selected: 0
    property int band: 0
    property string notice: ""
    property bool editing: false
    signal dismiss()
    readonly property var s: backend.state
    readonly property var m: s.values ?? ({})
    readonly property var cfg: s.settings ?? ({})
    readonly property bool ready: (s.knobs?.length ?? 0) === 4
    readonly property bool rtl: Qt.locale(strings.language).textDirection === Qt.RightToLeft
    readonly property color dim: Qt.alpha(theme.foreground, 0.66)
    readonly property color line: Qt.alpha(theme.foreground, 0.14)
    readonly property bool shortkeys: engaged && !editing && ready
    readonly property int padding: dropdown ? 0 : u(15)
    readonly property var micSource: option("beacn-mic")
    readonly property var output: option("output")
    readonly property var input: option("input")
    readonly property var base: ({ Overview: "", Assign: strings.t("Knob %1").arg(selected + 1),
        Device: strings.t("Audio & display"), Voice: strings.t("Voice processing"),
        Equalizer: strings.t("Microphone EQ"), Headphones: strings.t("Headphones"),
        Lighting: strings.t("Light ring"), Help: strings.t("Shortcuts") })
    implicitHeight: Math.ceil(content.implicitHeight + 2 * padding)
    focus: true

    function u(n) { return Math.round(n * theme.scale) }
    function format(n, places) { return Number(n).toLocaleString(Qt.locale(), "f", places) }
    function option(key) { return (s.choices ?? []).find(o => o.key === key) ?? ({}) }
    function has(field) { return typeof m[field] === "number" }
    function send(cmd) { if (ready) backend.send(cmd) }
    function edit(id, value) { if (has(id) && Number.isFinite(value)) send({op:"mic", id:id, value:value}) }
    function color(rgb) { return "#" + Math.round(rgb).toString(16).padStart(6, "0") }
    function readable(rgb) {
        const c = Qt.color(color(rgb))
        return theme.background.hslLightness > 0.5 ? Qt.darker(c, 1.65) : c
    }
    function name(o) {
        if (!o || !o.label) return strings.t("Unavailable")
        switch (o.key) {
        case "output": return strings.t("Output")
        case "input": return strings.t("Input")
        case "browser": return strings.t("Browser")
        case "music": return strings.t("Music")
        case "apps": return strings.t("All apps")
        case "monitor": return strings.t("Mic monitor")
        case "beacn-phones": return strings.t("BEACN Headphones")
        }
        return o.label
    }
    function go(where, index) {
        if (index !== undefined) selected = index
        editing = false
        forceActiveFocus(Qt.OtherFocusReason)
        page = where
        view.contentY = 0
    }
    function resetPanel() { go("Overview"); notice = "" }
    function back() { if (page === "Overview") dismiss(); else go("Overview") }
    // Say which it is to be. A press that comes twice or late must not turn a
    // microphone back on.
    function mute(index) {
        const knob = s.knobs?.[index]
        if (knob?.live) send({op:"mute",knob:index,muted:!knob.muted})
    }
    function muteSource(key, source) {
        if (source.live) send({op:"sourceMute",key:key,muted:!source.muted})
    }
    function reveal() {
        const item = Window.window?.activeFocusItem
        if (!item || !item.activeFocus || item === board || !engaged) return
        const at = item.mapToItem(content, 0, 0)
        if (at.y < view.contentY) view.contentY = Math.max(0, at.y - 4)
        else if (at.y + item.height > view.contentY + view.height)
            view.contentY = Math.max(0, Math.min(view.contentHeight - view.height, at.y + item.height - view.height + 4))
    }

    onSChanged: {
        if (s.error) { notice = s.error; dismissError.restart() }
        if (ready && !s.mic && ["Voice","Lighting","Headphones","Equalizer"].includes(page)) go("Overview")
    }
    Timer { id: dismissError; interval: 4300; onTriggered: board.notice = "" }
    Connections {
        target: board.Window.window
        function onActiveFocusItemChanged() { if (board.activeFocus) Qt.callLater(board.reveal) }
    }
    Shortcut { sequence: "Escape"; enabled: board.engaged && !board.editing; onActivated: board.back() }
    Shortcut { sequence: "Q"; enabled: board.shortkeys; onActivated: board.dismiss() }
    Shortcut { sequence: "?"; enabled: board.shortkeys; onActivated: board.go(board.page === "Help" ? "Overview" : "Help") }
    Shortcut { sequence: "D"; enabled: board.shortkeys; onActivated: board.go("Device") }
    Shortcut { sequence: "R"; enabled: board.shortkeys; onActivated: board.send({op:"refresh"}) }
    Shortcut { sequence: "M"; autoRepeat: false; enabled: board.shortkeys && board.micSource.live === true; onActivated: board.muteSource("beacn-mic", board.micSource) }
    Shortcut { sequence: "V"; enabled: board.shortkeys && !!board.s.mic; onActivated: board.go("Voice") }
    Shortcut { sequence: "E"; enabled: board.shortkeys && !!board.s.mic; onActivated: board.go("Equalizer") }
    Shortcut { sequence: "H"; enabled: board.shortkeys && !!board.s.mic; onActivated: board.go("Headphones") }
    Shortcut { sequence: "L"; enabled: board.shortkeys && !!board.s.mic; onActivated: board.go("Lighting") }
    Shortcut { sequence: "1"; autoRepeat: false; enabled: board.shortkeys; onActivated: board.mute(0) }
    Shortcut { sequence: "Ctrl+1"; enabled: board.shortkeys; onActivated: board.go("Assign", 0) }
    Shortcut { sequence: "2"; autoRepeat: false; enabled: board.shortkeys; onActivated: board.mute(1) }
    Shortcut { sequence: "Ctrl+2"; enabled: board.shortkeys; onActivated: board.go("Assign", 1) }
    Shortcut { sequence: "3"; autoRepeat: false; enabled: board.shortkeys; onActivated: board.mute(2) }
    Shortcut { sequence: "Ctrl+3"; enabled: board.shortkeys; onActivated: board.go("Assign", 2) }
    Shortcut { sequence: "4"; autoRepeat: false; enabled: board.shortkeys; onActivated: board.mute(3) }
    Shortcut { sequence: "Ctrl+4"; enabled: board.shortkeys; onActivated: board.go("Assign", 3) }
    Flickable {
        id: view
        objectName: "view"
        anchors.fill: parent
        anchors.margins: board.padding
        clip: true
        contentWidth: width
        contentHeight: content.implicitHeight
        boundsBehavior: Flickable.StopAtBounds
        flickableDirection: Flickable.VerticalFlick
        ScrollBar.vertical: ScrollBar {
            policy: view.contentHeight > view.height + 1 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
            width: 4
        }
        Column {
            id: content
            x: Math.round((view.width - width) / 2)
            width: Math.min(view.width - 4, board.u(500))
            LayoutMirroring.enabled: board.rtl
            LayoutMirroring.childrenInherit: true
            Item {
                width: parent.width
                height: board.u(45)
                visible: board.page !== "Overview" && board.ready
                ActionButton {
                    anchors.left: parent.left
                    id: previous
                    objectName: "back"
                    iconName: board.rtl ? "arrow-right" : "arrow-left"
                    hint: strings.t("Back")
                    flat: true
                    onClicked: board.go("Overview")
                }
                Ink {
                    anchors.left: previous.right
                    anchors.leftMargin: board.u(9)
                    anchors.right: parent.right
                    height: previous.height
                    font.bold: true
                    font.pixelSize: theme.font.title
                    text: board.base[board.page] ?? ""
                }
            }
            Loader {
                id: pane
                width: parent.width
                active: board.ready
                source: board.page + ".qml"
            }
            Column {
                width: parent.width
                spacing: board.u(12)
                visible: !board.ready
                Ink {
                    text: backend.failed ? strings.t("BEACN service is offline") : strings.t("Connecting…")
                    font.pixelSize: theme.font.title
                }
                Ink {
                    visible: backend.failed && !board.dropdown
                    width: parent.width
                    wrapMode: Text.WordWrap
                    color: board.dim
                    text: strings.t("Connect a BEACN Mic or Mix to start automatically.")
                }
                ActionButton {
                    visible: backend.failed
                    text: strings.t("Reconnect")
                    onClicked: backend.begin()
                }
            }
        }
    }
    Rectangle {
        visible: !!board.notice
        anchors.bottom: parent.bottom
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(board.width - 8, board.u(425))
        height: message.implicitHeight + board.u(16)
        color: theme.background
        border.color: board.dim
        Ink {
            id: message
            anchors.centerIn: parent
            width: parent.width - board.u(16)
            wrapMode: Text.Wrap
            text: board.notice
        }
        MouseArea { anchors.fill: parent; onClicked: board.notice = "" }
    }
}
