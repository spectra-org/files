# A stand-in for GVfs' udisks2 volume monitor on a private bus (the live
# checks devices.sh and notify.sh): owns org.gtk.vfs.UDisks2VolumeMonitor
# and lists no drives. SIGUSR1 adds a USB stick's volume, SIGUSR2 removes
# it, SIGHUP mounts it on argv[1] (a temp folder), as the real one does
# when a stick is plugged in and automounted; MountUnmount unmounts it.
# GVfs' proxy module in the service then takes the real path: the D-Bus
# signal, g_idle_add on GLib's default context, the GVolumeMonitor
# signal. Never udisks, never a real mount.
import signal
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

VOL = "(ssssssbbssa{ss}sa{sv})"
MNT = "(ssssssbsassa{sv})"
XML = f"""<node><interface name='org.gtk.Private.RemoteVolumeMonitor'>
<method name='IsSupported'><arg type='b' direction='out'/></method>
<method name='List'>
 <arg type='a(ssssbbbbbbbbuasa{{ss}}sa{{sv}})' direction='out'/>
 <arg type='a{VOL}' direction='out'/>
 <arg type='a{MNT}' direction='out'/>
</method>
<method name='MountUnmount'>
 <arg type='s' direction='in'/><arg type='s' direction='in'/>
 <arg type='u' direction='in'/><arg type='s' direction='in'/>
</method>
<signal name='VolumeAdded'><arg type='s'/><arg type='s'/><arg type='{VOL}'/></signal>
<signal name='VolumeChanged'><arg type='s'/><arg type='s'/><arg type='{VOL}'/></signal>
<signal name='VolumeRemoved'><arg type='s'/><arg type='s'/><arg type='{VOL}'/></signal>
<signal name='MountAdded'><arg type='s'/><arg type='s'/><arg type='{MNT}'/></signal>
<signal name='MountRemoved'><arg type='s'/><arg type='s'/><arg type='{MNT}'/></signal>
</interface></node>"""
NAME = "org.gtk.vfs.UDisks2VolumeMonitor"
PATH = "/org/gtk/Private/RemoteVolumeMonitor"
IFACE = "org.gtk.Private.RemoteVolumeMonitor"
ICON = ". GThemedIcon drive-removable-media-usb drive-removable-media"
where = sys.argv[1] if len(sys.argv) > 1 else "/nonexistent"
state = {"plugged": False, "mounted": False}


def volume():
    ids = {"unix-device": "/dev/fake1", "uuid": "1234-ABCD", "label": "FAKESTICK"}
    mount_id = "0x2" if state["mounted"] else ""
    return ("0x1", "FAKESTICK", ICON, "", "1234-ABCD", "", True, False, "", mount_id, ids, "", {})


def mount():
    return ("0x2", "FAKESTICK", ICON, "", "1234-ABCD", "file://" + where, True, "0x1", [], "", {})


def emit(sig, sig_type, value):
    v = GLib.Variant(f"(ss{sig_type})", (NAME, value[0], value))
    conn.emit_signal(None, PATH, IFACE, sig, v)
    print("fake-udisks:", sig, flush=True)


def call(c, sender, path, iface, method, params, inv):
    if method == "IsSupported":
        inv.return_value(GLib.Variant("(b)", (True,)))
    elif method == "List":
        vols = [volume()] if state["plugged"] else []
        mnts = [mount()] if state["mounted"] else []
        inv.return_value(GLib.Variant(f"(a(ssssbbbbbbbbuasa{{ss}}sa{{sv}})a{VOL}a{MNT})", ([], vols, mnts)))
    elif method == "MountUnmount" and state["mounted"]:
        state["mounted"] = False
        emit("MountRemoved", MNT, mount())
        emit("VolumeChanged", VOL, volume())
        inv.return_value(None)
    else:
        inv.return_dbus_error("org.gtk.Private.RemoteVolumeMonitor.NotFound", method)


def plug():
    if not state["plugged"]:
        state["plugged"] = True
        emit("VolumeAdded", VOL, volume())
    return True


def unplug():
    if state["plugged"]:
        if state["mounted"]:
            state["mounted"] = False
            emit("MountRemoved", MNT, mount())
        state["plugged"] = False
        emit("VolumeRemoved", VOL, volume())
    return True


def automount():
    plug()
    if not state["mounted"]:
        state["mounted"] = True
        emit("MountAdded", MNT, mount())
        emit("VolumeChanged", VOL, volume())
    return True


def acquired(c, name):
    print("fake-udisks: on the bus", flush=True)


conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
node = Gio.DBusNodeInfo.new_for_xml(XML)
conn.register_object(PATH, node.interfaces[0], call, None, None)
Gio.bus_own_name_on_connection(conn, NAME, Gio.BusNameOwnerFlags.NONE, acquired, None)
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR1, plug)
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGUSR2, unplug)
GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, signal.SIGHUP, automount)
GLib.MainLoop().run()
