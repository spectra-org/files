import QtQuick
import "../../../../core"
import "../../../../modules/files"
import "../.."
import "../../blocks"
import ".."
import "../fuzzy"
import "../files.js" as F

// A fuzzy ask (`Z` zoxide's folders, `z` the files under the folder): the
// FuzzyList over FilesKeys' model, the matches out of all in the head
// ("…" while the list still comes), fzf's keys in the foot.
//   ask (the service's), model (FuzzyModel); shown
FilesOverlay {
    id: root

    property var ask: null
    property var model: null

    readonly property bool loading: (model?.rev, model?.loading ?? false)
    readonly property int shown: list.shown

    icon: (ask?.base ?? "") === "" ? "bolt" : "travel_explore"
    title: ask?.title ?? ""
    // A list that stopped at its `max` says so with a +.
    count: (model?.rev, (model?.total ?? 0) + " / " + (model?.count ?? 0) + ((ask?.max ?? 0) > 0 && (model?.count ?? 0) >= ask.max ? "+" : "") + (loading ? " …" : ""))
    keys: [["↑ ↓", "move"], ["Enter", (ask?.base ?? "") === "" ? "jump" : "reveal", "<Enter>"], ["Esc", "cancel", "<Esc>"]]

    FuzzyList {
        id: list
        anchors.fill: parent
        anchors.topMargin: Look.space.xs
        model: root.model
        placeholder: (root.ask?.base ?? "") === "" ? "a folder you went to" : "a name under " + F.split(root.ask.base, FilesKeys.home).join("")
        iconOf: t => t.endsWith("/") || (root.ask?.base ?? "") === "" ? "folder" : FilesLook.icon(F.kindOf(t))
        tintOf: t => FilesLook.tint(t.endsWith("/") || (root.ask?.base ?? "") === "" ? "folder" : F.kindOf(t))
        onChosen: i => {
            root.model.cursor = i;
            FilesKeys.press("<Enter>");
        }
    }
}
