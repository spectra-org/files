import QtQuick
import "../../../../core"
import "../.."
import ".."

// A key cap: yazi's notation in the fixed-width font.
Rectangle {
    property alias text: t.text
    property color tint: Theme.onSurface

    height: Look.icon.md
    width: Math.max(height, t.implicitWidth + Look.space.sm + Look.space.xs)
    radius: Look.radiusSmall / 2
    color: Theme.surfaceContainerHighest

    Text {
        id: t
        anchors.centerIn: parent
        font.family: FilesLook.mono
        font.pixelSize: Look.type.caption.size
        font.weight: Font.DemiBold
        color: parent.tint
    }
}
