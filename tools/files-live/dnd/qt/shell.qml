// A Qt drop target (as a Qt app such as Dolphin): logs what a drop brings.
import Quickshell
import QtQuick

ShellRoot {
    FloatingWindow {
        title: "qttarget"
        implicitWidth: 600
        implicitHeight: 400
        color: "white"
        DropArea {
            anchors.fill: parent
            onEntered: d => console.log("qt enter formats:", d.formats, "supported:", d.supportedActions, "proposed:", d.proposedAction)
            onDropped: d => {
                console.log("qt drop action:", d.action, "urls:", d.urls);
                d.accept(Qt.CopyAction);
            }
        }
        Text {
            anchors.centerIn: parent
            text: "QT DROP"
        }
    }
}
