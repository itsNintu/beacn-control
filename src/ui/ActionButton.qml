import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls

T.AbstractButton {
    id: action
    property string iconName: ""
    property string hint: ""
    property color ink: theme.foreground
    property bool flat: false
    property bool chosen: false
    property int typeSize: theme.font.small
    property int glyphSize: Math.round(17 * theme.scale)
    Accessible.name: hint || text
    // All hints are application-owned translations.
    ToolTip.text: hint
    ToolTip.delay: 500
    ToolTip.visible: hovered && !!hint
    implicitHeight: Math.round(30 * theme.scale)
    implicitWidth: Math.max(implicitHeight, row.implicitWidth + (text ? Math.round(16 * theme.scale) : 0))
    focusPolicy: Qt.StrongFocus
    opacity: enabled ? 1 : 0.42
    hoverEnabled: true
    HoverHandler { cursorShape: Qt.PointingHandCursor }
    background: Rectangle {
        color: Qt.alpha(theme.foreground, action.pressed ? 0.24 : action.chosen ? 0.17 : action.hovered ? 0.085 : 0)
        border.width: action.visualFocus ? 2 : action.flat ? 0 : 1
        border.color: action.visualFocus ? theme.foreground : Qt.alpha(theme.foreground, action.hovered ? 0.64 : 0.32)
        radius: Math.min(theme.radius, 4)
    }
    contentItem: Item {
        Row {
            id: row
            anchors.centerIn: parent
            spacing: Math.round(5 * theme.scale)
            Glyph {
                name: action.iconName
                width: action.glyphSize
                height: width
                ink: action.ink
                anchors.verticalCenter: parent.verticalCenter
            }
            Ink {
                text: action.text
                visible: !!text
                width: Math.min(implicitWidth, Math.max(0, action.width - 8 -
                    (action.iconName ? action.glyphSize + row.spacing : 0)))
                color: action.ink
                font.pixelSize: action.typeSize
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }
}
