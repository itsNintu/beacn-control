import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Material
import "ui"

ApplicationWindow {
    id: app
    readonly property int panelWidth: Math.max(370, Math.round(402 * theme.scale))
    readonly property int available: Math.max(270, Screen.height - Math.round(68 * theme.scale))
    readonly property int panelHeight: Math.min(available, Math.round(666 * theme.scale))
    width: panelWidth
    height: panelHeight
    minimumWidth: floating ? panelWidth : 340
    maximumWidth: floating ? panelWidth : 16777215
    minimumHeight: floating ? panelHeight : 280
    maximumHeight: floating ? panelHeight : 16777215
    visible: true
    title: "BEACN Control"
    color: theme.background
    font.family: "monospace"
    font.pixelSize: theme.font.body
    Material.theme: theme.light ? Material.Light : Material.Dark
    Material.foreground: theme.foreground
    Material.background: theme.background
    Material.accent: theme.accent

    QtObject {
        id: strings
        readonly property string language: translator.language
        function t(key: string): string {
            const languageTag = language
            return qsTranslate("BEACN", key)
        }
    }
    Board {
        id: controls
        objectName: "board"
        anchors.fill: parent
        onDismiss: app.close()
    }
}
