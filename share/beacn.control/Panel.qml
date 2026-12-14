import QtQuick
import QtQuick.Controls.Material
import qs.Commons
import qs.Commons as Shell
import qs.Ui
import "ui" as Beacn

Panel {
    id: root
    moduleName: "beacn.control"
    ipcTarget: "beacn.control"
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight
    onOpenedChanged: {
        if (opened) panel.ensureContent()?.openSession()
        else panel.loadedContent?.closeSession()
    }

    BarIconButton {
        id: button
        anchors.fill: parent
        bar: root.bar
        iconComponent: Beacn.Glyph {
            name: "sliders-vertical"
            implicitWidth: 24
            ink: button.active && button.useActiveColor ? button.activeColor : button.foreground
        }
        tooltipText: "BEACN Control"
        onPressed: mouseButton => {
            if (mouseButton === Qt.LeftButton || mouseButton === Qt.RightButton) root.toggle()
        }
    }
    KeyboardPanel {
        id: panel
        anchorItem: button
        owner: root
        bar: root.bar
        open: root.opened
        focusTarget: panel.loadedContent
        contentWidth: fittedContentWidth(Style.space(374))
        contentHeight: fittedContentHeight(loadedContentHeight)
        padding: Style.space(12)

        content: FocusScope {
            implicitHeight: controls.implicitHeight
            function openSession() { controls.resetPanel(); backend.begin() }
            function closeSession() { backend.end(); controls.resetPanel() }
            QtObject {
                id: theme
                readonly property color foreground: Shell.Color.popups.text
                readonly property color background: Shell.Color.popups.background
                readonly property color accent: Shell.Color.accent
                readonly property int radius: Style.cornerRadius
                readonly property real scale: Style.effectiveSpacingScale
                readonly property var font: ({
                    caption: Style.font.caption, small: Style.font.bodySmall, body: Style.font.body,
                    title: Style.font.title, display: Style.font.display, large: Style.font.displayLarge
                })
            }
            Shell.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }
            Session {
                id: backend
                demoMode: root.moduleName === "preview"
            }
            Beacn.Board {
                id: controls
                objectName: "beacnBoard"
                anchors.fill: parent
                dropdown: true
                engaged: root.opened
                Material.theme: theme.background.hslLightness > 0.5 ? Material.Light : Material.Dark
                Material.accent: theme.accent
                Material.background: theme.background
                Material.foreground: theme.foreground
                onDismiss: root.close()
            }
        }
    }
}
