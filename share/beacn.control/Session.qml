import QtQuick
import Quickshell.Io

Item {
    id: client
    visible: false
    property bool requested: false
    property bool closing: false
    property bool demoMode: false
    property bool failed: false
    property var state: ({})

    function begin() {
        requested = true
        if (helper.running || closing) return
        state = {}
        failed = false
        helper.running = true
        startup.restart()
    }
    function end() {
        requested = false
        startup.stop()
        if (!closing && helper.running) {
            closing = true
            helper.write("close\n")
        }
    }
    function send(cmd) {
        if (requested && !closing && helper.running) helper.write(JSON.stringify(cmd) + "\n")
    }
    function receive(line) {
        if (!requested || closing || !line || line.length > 1024 * 1024) return
        let data
        try { data = JSON.parse(line) } catch (e) { return }
        if (!data || !Array.isArray(data.knobs) || data.knobs.length !== 4 ||
            !data.settings || !Array.isArray(data.choices)) return
        state = data
        failed = false
        startup.stop()
    }
    Timer {
        id: startup
        interval: 6000
        onTriggered: {
            client.failed = true
            if (helper.running) helper.running = false
        }
    }
    Process {
        id: helper
        command: ["beacnctl", client.demoMode ? "demo" : "watch"]
        stdinEnabled: true
        stdout: SplitParser { onRead: line => client.receive(line) }
        onExited: {
            startup.stop()
            const wasClosing = client.closing
            client.closing = false
            if (!client.requested) return
            if (wasClosing) Qt.callLater(() => { if (client.requested) client.begin() })
            else {
                client.state = {}
                client.failed = true
            }
        }
    }
}
