#!/usr/bin/env python3
# A GTK3 drop target (as Firefox/Zen): logs offered targets, action, uris.
#   target3.py <log>
import sys
import gi
gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gtk, Gdk  # noqa: E402
LOG = sys.argv[1]


def log(*a):
    with open(LOG, "a") as f:
        print(*a, file=f, flush=True)


w = Gtk.Window(title="gtk3target")
w.set_wmclass("gtk3target", "gtk3target")
w.set_default_size(600, 400)
lab = Gtk.Label(label="GTK3 DROP")
w.add(lab)
lab.drag_dest_set(Gtk.DestDefaults.ALL, [], Gdk.DragAction.COPY | Gdk.DragAction.MOVE)
lab.drag_dest_add_uri_targets()


def motion(widget, ctx, x, y, t):
    log("gtk3 motion targets:", [str(a) for a in ctx.list_targets()], "actions:", int(ctx.get_actions()))
    return False


def received(widget, ctx, x, y, data, info, t):
    log("gtk3 drop action:", int(ctx.get_selected_action()), "uris:", " ".join(data.get_uris()))


lab.connect("drag-data-received", received)
lab.connect("drag-motion", motion)
w.connect("destroy", Gtk.main_quit)
w.show_all()
log("gtk3 ready")
Gtk.main()
