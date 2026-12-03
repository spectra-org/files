import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../overlays"

// A toolbar button's tooltip (156): what it does and the key that does
// the same, under the button (FilesBar.tip; the view places it).
//   text, key
Surface {
    id: root

    property string text: ""
    property string key: ""

    level: "highest"
    floating: true
    radius: Look.radiusSmall
    width: row.implicitWidth + 2 * Look.space.sm
    height: Look.control.sm - Look.space.xs

    Row {
        id: row
        anchors.centerIn: parent
        spacing: Look.space.sm
        Label {
            anchors.verticalCenter: parent.verticalCenter
            role: "bodySmall"
            text: root.text
        }
        FilesKey {
            anchors.verticalCenter: parent.verticalCenter
            visible: root.key !== ""
            text: root.key
            tint: Theme.onSurfaceVariant
        }
    }
}
