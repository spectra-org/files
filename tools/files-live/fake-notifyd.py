# A stand-in notification server on a private bus (notify.sh): owns
# org.freedesktop.Notifications and prints every Notify as one line
# (summary | body | icon | urgency). Never the session's.
import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib  # noqa: E402

XML = """<node><interface name='org.freedesktop.Notifications'>
<method name='Notify'>
 <arg type='s' direction='in'/><arg type='u' direction='in'/><arg type='s' direction='in'/>
 <arg type='s' direction='in'/><arg type='s' direction='in'/><arg type='as' direction='in'/>
 <arg type='a{sv}' direction='in'/><arg type='i' direction='in'/><arg type='u' direction='out'/>
</method>
<method name='GetServerInformation'>
 <arg type='s' direction='out'/><arg type='s' direction='out'/><arg type='s' direction='out'/><arg type='s' direction='out'/>
</method>
</interface></node>"""
n = [0]


def call(c, sender, path, iface, method, params, inv):
    if method == "Notify":
        app, _, icon, summary, body, _, hints, _ = params.unpack()
        n[0] += 1
        print(f"NOTIFY {app} | {summary} | {body} | {icon} | urgency {hints.get('urgency')}", flush=True)
        inv.return_value(GLib.Variant("(u)", (n[0],)))
    else:
        inv.return_value(GLib.Variant("(ssss)", ("fake", "spectra", "0", "1.2")))


def acquired(c, name):
    print("fake-notifyd: on the bus", flush=True)


conn = Gio.bus_get_sync(Gio.BusType.SESSION, None)
node = Gio.DBusNodeInfo.new_for_xml(XML)
conn.register_object("/org/freedesktop/Notifications", node.interfaces[0], call, None, None)
Gio.bus_own_name_on_connection(conn, "org.freedesktop.Notifications", Gio.BusNameOwnerFlags.NONE, acquired, None)
GLib.MainLoop().run()
