#!/usr/bin/env python3
"""Dans la machine virtuelle, en root : une fausse charniere, et un faux capteur de position. On leur parle par /tmp/charniere : « replie », « ouvert », ou le sens de l'ecran."""
import fcntl, os, struct

from gi.repository import Gio, GLib

f = os.open("/dev/uinput", os.O_WRONLY)
fcntl.ioctl(f, 0x40045564, 5)  # UI_SET_EVBIT, EV_SW
fcntl.ioctl(f, 0x4004556D, 1)  # UI_SET_SWBIT, SW_TABLET_MODE
fcntl.ioctl(f, 0x405C5503, struct.pack("<HHHH80sI", 0x19, 1, 1, 1, b"Charniere d'essai", 0))  # UI_DEV_SETUP
fcntl.ioctl(f, 0x5501)  # UI_DEV_CREATE
NOM, CHEMIN = "net.hadess.SensorProxy", "/net/hadess/SensorProxy"
XML = f"""<node><interface name="{NOM}"><method name="ClaimAccelerometer"/><method name="ReleaseAccelerometer"/>
<property name="HasAccelerometer" type="b" access="read"/><property name="AccelerometerOrientation" type="s" access="read"/></interface></node>"""
sens = "normal"
bus = Gio.bus_get_sync(Gio.BusType.SYSTEM)


def appel(_bus, _qui, _chemin, _interface, methode, _args, reponse):
    print(methode, flush=True); reponse.return_value(None)


bus.register_object(CHEMIN, Gio.DBusNodeInfo.new_for_xml(XML).interfaces[0], appel, lambda *a: GLib.Variant("b", True) if a[4] == "HasAccelerometer" else GLib.Variant("s", sens), None)
Gio.bus_own_name_on_connection(bus, NOM, 0, None, lambda *_: print("NOM PERDU", flush=True))
if os.path.exists("/tmp/charniere"):
    os.remove("/tmp/charniere")
os.mkfifo("/tmp/charniere")


def ordre(prise, *_):
    global sens
    for mot in os.read(prise, 200).decode().split():
        if mot in ("replie", "ouvert"):
            os.write(f, struct.pack("<qqHHi", 0, 0, 5, 1, mot == "replie") + struct.pack("<qqHHi", 0, 0, 0, 0, 0))
        else:
            sens = mot
            bus.emit_signal(None, CHEMIN, "org.freedesktop.DBus.Properties", "PropertiesChanged", GLib.Variant("(sa{sv}as)", (NOM, {"AccelerometerOrientation": GLib.Variant("s", sens)}, [])))
    return True


GLib.unix_fd_add_full(0, os.open("/tmp/charniere", os.O_RDWR), GLib.IO_IN, ordre, None)
print("PRET", flush=True)
GLib.MainLoop().run()
