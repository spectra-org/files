#!/usr/bin/env python3
# A virtual pointer (wlr-virtual-pointer) on WAYLAND_DISPLAY for dnd.sh, after
# the shell's tools/demo/pointer.py. Commands on a FIFO, one per line:
#   move x y | glide x y ms | press | release | click
#   pointer.py <fifo> <protocol xml> <width> <height>
import os
import sys
import tempfile
import time
from pywayland.client import Display
from pywayland.scanner import Protocol

FIFO, XML, W, H = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
gen = tempfile.mkdtemp(prefix="vptr")
pkg = os.path.join(gen, "vptr")
os.mkdir(pkg)
proto = Protocol.parse_file(XML)
proto.output(pkg, {"wl_seat": "wayland", "wl_output": "wayland",
                   "zwlr_virtual_pointer_manager_v1": proto.name, "zwlr_virtual_pointer_v1": proto.name})
open(os.path.join(pkg, "__init__.py"), "w").close()
with open(os.path.join(pkg, "wayland.py"), "w") as f:
    f.write("from pywayland.protocol.wayland import *  # noqa\n")
sys.path.insert(0, gen)
from vptr.wlr_virtual_pointer_unstable_v1 import ZwlrVirtualPointerManagerV1  # noqa
from pywayland.protocol.wayland import WlSeat  # noqa

display = Display()
display.connect()
found = {}


def on_global(registry, name, interface, version):
    if interface == "wl_seat":
        found["seat"] = registry.bind(name, WlSeat, 1)
    elif interface == "zwlr_virtual_pointer_manager_v1":
        found["manager"] = registry.bind(name, ZwlrVirtualPointerManagerV1, 1)


registry = display.get_registry()
registry.dispatcher["global"] = on_global
display.roundtrip()
pointer = found["manager"].create_virtual_pointer(found["seat"])
display.roundtrip()
print("pointer: ready", file=sys.stderr, flush=True)
at = [0, 0]


def ms():
    return int(time.monotonic() * 1000) & 0xFFFFFFFF


def move(x, y):
    pointer.motion_absolute(ms(), x, y, W, H)
    pointer.frame()
    display.flush()
    at[:] = [x, y]


def button(state):
    pointer.button(ms(), 0x110, state)
    pointer.frame()
    display.flush()


while True:
    with open(FIFO) as f:
        for line in f:
            w = line.split()
            if not w:
                continue
            if w[0] == "move":
                move(int(w[1]), int(w[2]))
            elif w[0] == "glide":
                x0, y0 = at
                x1, y1, steps = int(w[1]), int(w[2]), max(1, int(w[3]) * 60 // 1000)
                for i in range(1, steps + 1):
                    t = i / steps
                    move(round(x0 + (x1 - x0) * t), round(y0 + (y1 - y0) * t))
                    time.sleep(1 / 60)
            elif w[0] == "press":
                button(1)
            elif w[0] == "release":
                button(0)
            elif w[0] == "click":
                button(1)
                time.sleep(0.06)
                button(0)
            display.roundtrip()
            print("done", line.strip(), file=sys.stderr, flush=True)
