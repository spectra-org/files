pragma Singleton

import Quickshell
import QtQuick
import "../../core"

// The window's connection to `spectra-files` (ServiceLink; docs/protocol.md):
// the window of the main session, or of one pick (SPECTRA_FILES_SESSION,
// set by the portal for its picker windows). Starts the service when none
// answers. Data only; file names are never logged.
//   view, rows, parent, parentCursor, preview, tasks, keymap, places,
//   settings, spot: the last of each
//   asked(ask), askMore(more), noticed(notice), closed(): one-off messages
//   send(obj), run(seq, cmds), connected
Singleton {
    id: root

    readonly property string session: Quickshell.env("SPECTRA_FILES_SESSION") ?? ""
    readonly property bool picking: session !== ""
    readonly property bool connected: link.connected && link.versionOk
    // false: no service (the gallery fills the properties itself).
    property bool live: true
    // A service answered once since the window started.
    property bool answered: false

    property var view: null
    property var rows: ({
            path: "",
            rev: 0,
            offset: 0,
            count: 0,
            rows: []
        })
    property var parent: ({
            offset: 0,
            count: 0,
            rows: []
        })
    property int parentCursor: 0
    property var preview: null
    property var tasks: []
    property var keymap: ({})
    // The header's Places popup (`places --list`) and the settings page.
    property var places: []
    property var settings: null
    // The hovered file's facts (`spot`, Tab).
    property var spot: null

    signal asked(var ask)
    signal askDone(int id)
    // A fuzzy ask's next items ({id, items, done}).
    signal askMore(var more)
    signal noticed(var notice)
    signal clipboard(string text)
    signal settingsCame
    signal spotCame
    // A Nextcloud overlay (174) and an address to open (the user pressed for it).
    signal ncPanel(var panel)
    signal url(string url)
    signal closed

    function send(obj: var): void {
        if (connected)
            link.send(obj);
    }

    ServiceLink {
        id: link
        app: "files"
        binEnv: "SPECTRA_FILES"
        client: root.picking ? "pick:" + root.session : "window"
        // Started: try again soon, the service answers within a few 10 ms.
        retryMs: starting ? 100 : 2000
        onHello: root.answered = true
        onLost: {
            if (!root.live)
                return;
            root.view = null;
            // A picker without its service has nothing left to show.
            if (root.picking) {
                root.closed();
                return;
            }
            // The window's first try found none: start one now, not on the
            // next retry (else the window waits empty for ~4 s). Once one
            // answered, a lost one (a handover) gets the retry's start.
            if (!root.answered)
                link.start();
        }
        onRetried: {
            if (!root.picking && root.live)
                link.start();
        }
        onMessage: msg => {
            switch (msg.type) {
            case "view":
                root.view = msg;
                break;
            case "rows":
                if (msg.which === "current")
                    root.rows = msg.rows;
                else if (msg.which === "places")
                    root.places = msg.rows.rows ?? [];
                else {
                    root.parent = msg.rows;
                    root.parentCursor = parseInt(String(msg.which).split(":")[1] ?? "0") || 0;
                }
                break;
            case "preview":
                root.preview = msg;
                break;
            case "tasks":
                root.tasks = msg.list ?? [];
                break;
            case "settings":
                root.settings = msg;
                root.settingsCame();
                break;
            case "spot":
                root.spot = msg;
                root.spotCame();
                break;
            case "keymap":
                root.keymap = msg.layers ?? {};
                break;
            case "ask":
                root.asked(msg);
                break;
            case "ask_more":
                root.askMore(msg);
                break;
            case "ask_done":
                root.askDone(msg.id);
                break;
            case "notice":
                root.noticed(msg);
                break;
            case "nextcloud":
                root.ncPanel(msg);
                break;
            case "open_url":
                root.url(msg.url ?? "");
                break;
            case "clipboard":
                root.clipboard(msg.text ?? "");
                break;
            case "close":
            case "bye":
                root.closed();
                break;
            case "error":
                console.warn("files: " + (msg.message ?? "error"));
                break;
            }
        }
    }
}
