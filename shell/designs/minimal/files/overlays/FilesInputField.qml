import QtQuick
import "../../../../core"
import "../.."
import "../../blocks"
import ".."
import "../../../../modules/files"

// The input line's field (the input box, the header's path bar): the text
// with the caret (a bar while inserting, a block in normal mode), the
// selection (vi's visual range or a desktop one: Ctrl+A, Shift, a drag)
// and the vi mode. The mouse: a click puts the caret, a drag selects (vi
// as Ed.point says), a double click selects a word, a triple click all, a
// middle click pastes the primary
// selection there.
//   shown (the text, dots for a password), cursor, mode, selection ([from,
//   to) or null),
//   secret, showMode, textRole
Rectangle {
    id: root

    property string shown: ""
    property int cursor: 0
    property string mode: "insert"
    property var selection: null
    property bool secret: false
    // The vi mode at the end (the path bar has none: Esc closes it).
    property bool showMode: true
    property string textRole: "input"

    height: Look.control.md
    radius: Look.radiusSmall
    color: Theme.surface
    border.width: Look.stroke.ring
    border.color: Theme.primary

    TextMetrics {
        id: before
        font: field.font
        text: root.shown.slice(0, root.cursor)
    }
    TextMetrics {
        id: here
        font: field.font
        text: root.shown.slice(root.cursor, root.cursor + 1) || " "
    }
    TextMetrics {
        id: selFrom
        font: field.font
        text: root.shown.slice(0, root.selection?.[0] ?? 0)
    }
    TextMetrics {
        id: selTo
        font: field.font
        text: root.shown.slice(0, root.selection?.[1] ?? 0)
    }

    Item {
        id: inner
        anchors.fill: parent
        // A pill (the path bar) keeps its text off the round end.
        anchors.leftMargin: root.radius >= root.height / 2 ? Look.space.lg : Look.space.md
        anchors.rightMargin: (root.radius >= root.height / 2 ? Look.space.lg : Look.space.md) + (root.showMode ? modeLabel.width + Look.space.sm : 0)
        clip: true
        // A long text scrolls so the caret stays in sight.
        readonly property real scroll: Math.max(0, before.advanceWidth + here.advanceWidth - width)

        Rectangle {
            visible: root.selection !== null
            x: selFrom.advanceWidth - inner.scroll
            width: selTo.advanceWidth - selFrom.advanceWidth
            anchors.verticalCenter: parent.verticalCenter
            height: field.font.pixelSize + Look.space.xs
            color: Theme.primaryContainer
        }
        Rectangle {
            x: before.advanceWidth - inner.scroll
            anchors.verticalCenter: parent.verticalCenter
            width: root.mode === "insert" ? Look.stroke.ring : here.advanceWidth
            height: field.font.pixelSize + Look.space.xs
            color: Theme.primary
            opacity: root.mode === "insert" ? 1 : 0.5
        }
        Label {
            id: field
            x: -inner.scroll
            anchors.verticalCenter: parent.verticalCenter
            role: root.textRole
            color: Theme.onSurface
            text: root.shown
        }
        FontMetrics {
            id: metrics
            font: field.font
        }
        // Takes the middle click (Qt pastes the primary selection into a
        // TextInput); its text goes to the input line at once.
        TextInput {
            id: primary
            anchors.fill: parent
            opacity: 0
            activeFocusOnPress: false
            selectByMouse: false
            enabled: !root.secret
            onTextChanged: {
                if (text === "")
                    return;
                const t = text;
                clear();
                FilesMouse.pasteAt(fieldArea.lastAt, t);
            }
        }
        MouseArea {
            id: fieldArea
            property int from: 0
            property int lastAt: 0
            anchors.fill: parent
            acceptedButtons: Qt.LeftButton
            cursorShape: Qt.IBeamCursor
            hoverEnabled: true
            function at(x: real): int {
                x += inner.scroll;
                let best = 0;
                for (let i = 1; i <= root.shown.length; i++)
                    if (Math.abs(metrics.advanceWidth(root.shown.slice(0, i)) - x) < Math.abs(metrics.advanceWidth(root.shown.slice(0, best)) - x))
                        best = i;
                return best;
            }
            // A press soon after a double click: the third click.
            property real doubleAt: 0
            property bool tripled: false
            onPositionChanged: m => {
                lastAt = at(m.x);
                if (pressed && !tripled)
                    FilesMouse.caret(lastAt, from);
            }
            onPressed: m => {
                from = at(m.x);
                tripled = Date.now() - doubleAt < Qt.styleHints.mouseDoubleClickInterval;
                if (tripled)
                    FilesMouse.selectAll();
                else
                    FilesMouse.caret(from, null);
            }
            onDoubleClicked: m => {
                doubleAt = Date.now();
                FilesMouse.word(at(m.x));
            }
        }
    }
    Label {
        id: modeLabel
        visible: root.showMode
        anchors.right: parent.right
        anchors.rightMargin: Look.space.md
        anchors.verticalCenter: parent.verticalCenter
        role: "caption"
        font.weight: Look.type.label.weight
        color: Theme.outline
        text: ({
                insert: "INS",
                normal: "NOR",
                visual: "VIS",
                replace: "REP"
            })[root.mode] ?? ""
    }
}
