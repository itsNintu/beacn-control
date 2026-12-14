import QtQuick

Ink {
    width: parent.width
    color: board.dim
    font.pixelSize: theme.font.caption
    font.capitalization: Font.AllUppercase
    font.bold: true
    font.letterSpacing: board.rtl ? 0 : 0.7
    bottomPadding: board.u(8)
}
