#!/usr/bin/env python3
# A GTK4 window for the drag-and-drop check: the left half takes drops and
# logs the offered mime types, the action and the files; the right half is
# a drag source of one file (argv[2]) for a drop into Files.
#   target.py <log> <file to offer>
import sys
import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
from gi.repository import Gtk, Gdk, Gio, GLib, GObject  # noqa: E402

LOG, OFFER = sys.argv[1], sys.argv[2]


def log(*a):
    with open(LOG, "a") as f:
        print(*a, file=f, flush=True)


def on_activate(app):
    win = Gtk.ApplicationWindow(application=app, title="dndtarget")
    win.set_default_size(800, 600)
    box = Gtk.Box(orientation=Gtk.Orientation.HORIZONTAL, homogeneous=True)
    drop = Gtk.Label(label="DROP HERE")
    src = Gtk.Label(label="DRAG ME")
    box.append(drop)
    box.append(src)
    win.set_child(box)

    t = Gtk.DropTarget.new(Gdk.FileList, Gdk.DragAction.COPY | Gdk.DragAction.MOVE | Gdk.DragAction.LINK)
    t.set_preload(True)

    def enter(t, x, y):
        d = t.get_current_drop()
        log("enter formats:", d.get_formats().to_string(), "actions:", int(d.get_actions()))
        return Gdk.DragAction.COPY

    def dropped(t, value, x, y):
        files = value.get_files() if hasattr(value, "get_files") else list(value)
        log("drop action:", int(t.get_current_drop().get_actions()), "uris:", " ".join(f.get_uri() for f in files))
        return True
    t.connect("enter", enter)
    t.connect("drop", dropped)
    drop.add_controller(t)

    s = Gtk.DragSource(actions=Gdk.DragAction.COPY | Gdk.DragAction.MOVE)

    def prepare(s, x, y):
        log("drag-out prepare")
        fl = Gdk.FileList.new_from_list([Gio.File.new_for_path(OFFER)])
        v = GObject.Value(Gdk.FileList, fl)
        return Gdk.ContentProvider.new_for_value(v)

    def end(s, drag, delete):
        log("drag-out end action:", int(drag.get_selected_action()), "delete:", delete)
    s.connect("prepare", prepare)
    s.connect("drag-end", end)
    src.add_controller(s)
    win.present()
    log("ready")


app = Gtk.Application(application_id="org.spectra.dndtarget", flags=Gio.ApplicationFlags.NON_UNIQUE)
app.connect("activate", on_activate)
app.run([])
