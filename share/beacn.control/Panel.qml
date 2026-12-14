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
    readonly property bool available: moduleName === "preview" || usb.connected
    visible: available
    readonly property var sessionContent: panel.loadedContent
    implicitWidth: available ? button.implicitWidth : 0
    implicitHeight: available ? button.implicitHeight : 0
    UsbPresence { id: usb; active: root.moduleName !== "preview" }
    onAvailableChanged: if (!available && opened) close()
    onOpenedChanged: {
        if (opened && !available) { close(); return }
        if (opened) panel.ensureContent()?.openSession()
        else root.sessionContent?.closeSession()
    }

    BarIconButton {
        id: button
        anchors.fill: parent
        bar: root.bar
        iconComponent: Beacn.Glyph {
            name: "sliders-vertical"
            implicitWidth: 24
            ink: button.active && button.useActiveColor ? button.activeColor : button.foreground
            // Keep the icon's padding when Omarchy measures the artwork.
            Rectangle { anchors.fill: parent; color: "transparent" }
            // Filter the original pixel grid at fractional display scales.
            layer.enabled: true
            layer.textureSize: Qt.size(width, height)
            layer.smooth: true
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
                readonly property var popupColors: Shell.Color.popups
                readonly property var typeSizes: Style.font
                readonly property color foreground: popupColors.text
                readonly property color background: popupColors.background
                readonly property color accent: Shell.Color.accent
                readonly property int radius: Style.cornerRadius
                readonly property real scale: Style.effectiveSpacingScale
                readonly property var font: ({
                    caption: typeSizes.caption, small: typeSizes.bodySmall, body: typeSizes.body,
                    title: typeSizes.title, display: typeSizes.display, large: typeSizes.displayLarge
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
