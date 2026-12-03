import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"

// A preview's facts: label, value rows (the image's own look, 153 FM1).
//   facts: [[label, value]]; empty values are left out
Column {
    id: root

    property var facts: []

    spacing: Look.space.xs

    Repeater {
        model: root.facts.filter(f => (f[1] ?? "") !== "")
        Row {
            required property var modelData
            width: root.width
            spacing: Look.space.sm
            Label {
                width: Look.space.xxl * 3
                role: "bodySmall"
                color: Theme.outline
                text: parent.modelData[0]
            }
            Label {
                width: parent.width - Look.space.xxl * 3 - parent.spacing
                role: "bodySmall"
                color: Theme.onSurfaceVariant
                elide: Text.ElideMiddle
                text: parent.modelData[1]
            }
        }
    }
}
