#!/usr/bin/env python3
"""Dans la machine virtuelle, en root : un faux stylet. On lui parle par /tmp/stylet, en points d'une image de 1920x1200 :
« trait x y x2 y2 force force2 », « bouton x y », ou « menu x y » : le bouton, puis il reste au-dessus."""
import fcntl, os, struct, time

L, H = 26000, 16250  # une dalle de 12 pouces, au centieme de millimetre
CLE, AXE = 1, 3
STYLET, TOUCHE, BOUTON = 0x140, 0x14A, 0x14B
X, Y, FORCE, LOIN, PENCHE_X, PENCHE_Y = 0, 1, 24, 25, 26, 27
f = os.open("/dev/uinput", os.O_WRONLY)
for t in (CLE, AXE):
    fcntl.ioctl(f, 0x40045564, t)
for k in (STYLET, TOUCHE, BOUTON):
    fcntl.ioctl(f, 0x40045565, k)
fcntl.ioctl(f, 0x4004556E, 1)  # le stylet est sur l'ecran lui-meme
for axe, bas, haut, finesse in ((X, 0, L, 100), (Y, 0, H, 100), (FORCE, 0, 4095, 0), (LOIN, 0, 63, 0), (PENCHE_X, -60, 60, 57), (PENCHE_Y, -60, 60, 57)):
    fcntl.ioctl(f, 0x40045567, axe)
    fcntl.ioctl(f, 0x401C5504, struct.pack("<HHiiiiii", axe, 0, 0, bas, haut, 0, 0, finesse))
fcntl.ioctl(f, 0x405C5503, struct.pack("<HHHH80sI", 0x18, 0x1234, 1, 1, b"Stylet d'essai", 0))
fcntl.ioctl(f, 0x5501)


def dit(*quoi):
    os.write(f, b"".join(struct.pack("<qqHHi", 0, 0, *q) for q in quoi + ((0, 0, 0),))); time.sleep(.01)


def ou(x, y, force=0.0):
    return (AXE, X, int(x / 1920 * L)), (AXE, Y, int(y / 1200 * H)), (AXE, FORCE, int(force * 4095)), (AXE, LOIN, 0 if force else 20), (AXE, PENCHE_X, 20)


time.sleep(2)
dit(*ou(5, 600), (CLE, STYLET, 1)); dit((CLE, STYLET, 0))  # libinput apprend qu'il dit quand il s'eloigne
if os.path.exists("/tmp/stylet"):
    os.remove("/tmp/stylet")
os.mkfifo("/tmp/stylet"); os.chmod("/tmp/stylet", 0o666)
print("PRET", flush=True)
while True:
    for ligne in open("/tmp/stylet"):
        quoi, *n = ligne.split(); x, y, *n = map(float, n)
        dit(*ou(x, y), (CLE, STYLET, 1)); dit(*ou(x + 1, y))
        if quoi in ("bouton", "menu"):
            dit((CLE, BOUTON, 1)); time.sleep(.05); dit((CLE, BOUTON, 0))
        else:
            x2, y2, a, b = n
            dit(*ou(x, y, a), (CLE, TOUCHE, 1))
            for i in range(1, 41):
                k = i / 40; dit(*ou(x + (x2 - x) * k, y + (y2 - y) * k, a + (b - a) * k))
            time.sleep(.1); dit(*ou(x2, y2), (CLE, TOUCHE, 0))
        if quoi != "menu":
            time.sleep(.05); dit((CLE, STYLET, 0))
        print("FAIT", quoi, flush=True)
