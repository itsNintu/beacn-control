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
            farewell.restart()
        }
    }
    function send(cmd) {
        if (requested && !closing && helper.running) helper.write(JSON.stringify(cmd) + "\n")
    }
    function receive(line) {
        if (!requested || closing || !line) return
        let data
        try { data = JSON.parse(line) } catch (e) { return }
        if (!data || !Array.isArray(data.knobs) || data.knobs.length !== 4 ||
            !data.settings || !Array.isArray(data.choices)) return
        state = data
        failed = false
        startup.stop()
    }
    // The helper can no longer be made sense of, or never said a word.
    function abandon() {
        if (requested && !closing) {
            startup.stop()
            state = {}
            failed = true
        }
        halt()
    }
    function halt() {
        helper.running = false
        if (helper.running) overdue.restart()
    }
    Timer {
        id: startup
        interval: 6000
        onTriggered: client.abandon()
    }
    // Asked to close, the helper leaves at once. The next one waits for that,
    // so one that stays is told to stop and then made to.
    Timer {
        id: farewell
        interval: 2000
        onTriggered: client.halt()
    }
    Timer {
        id: overdue
        interval: 4000
        onTriggered: helper.signal(9)
    }
    Process {
        id: helper
        command: ["beacnctl", client.demoMode ? "demo" : "watch"]
        stdinEnabled: true
        stdout: Lines {
            id: output
            onLine: text => client.receive(text)
            onBroken: client.abandon()
        }
        onExited: {
            startup.stop()
            farewell.stop()
            overdue.stop()
            output.reset()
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
