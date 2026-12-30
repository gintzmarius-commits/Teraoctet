#!/usr/bin/env python3
"""Dans la machine virtuelle, en root : un faux pave tactile de 100 x 70 mm. On lui parle par /tmp/pave, en millimetres :
« doigts 3 0 -35 » : trois doigts qui glissent vers le haut, ou « touche » : un doigt, pose puis leve."""
import fcntl, os, struct, time

L, H, FIN = 4000, 2800, 40  # quarante points par millimetre
CLE, AXE = 1, 3
TOUCHE, COMBIEN = 0x14A, {1: 0x145, 2: 0x14D, 3: 0x14E, 4: 0x14F}
X, Y, CASE, MX, MY, QUI = 0, 1, 0x2F, 0x35, 0x36, 0x39
f = os.open("/dev/uinput", os.O_WRONLY)
for t in (CLE, AXE):
    fcntl.ioctl(f, 0x40045564, t)
for k in (0x110, TOUCHE, *COMBIEN.values()):
    fcntl.ioctl(f, 0x40045565, k)
for p in (0, 2):  # il deplace une fleche, et il s'enfonce tout entier
    fcntl.ioctl(f, 0x4004556E, p)
for axe, haut, finesse in ((X, L, FIN), (Y, H, FIN), (CASE, 4, 0), (MX, L, FIN), (MY, H, FIN), (QUI, 65535, 0)):
    fcntl.ioctl(f, 0x40045567, axe)
    fcntl.ioctl(f, 0x401C5504, struct.pack("<HHiiiiii", axe, 0, 0, 0, haut, 0, 0, finesse))
fcntl.ioctl(f, 0x405C5503, struct.pack("<HHHH80sI", 0x18, 0x1234, 2, 1, b"Pave d'essai", 0))
fcntl.ioctl(f, 0x5501)


def dit(*quoi):
    os.write(f, b"".join(struct.pack("<qqHHi", 0, 0, *q) for q in quoi + ((0, 0, 0),))); time.sleep(.01)


def ou(n, dx, dy):
    x, y = [int((50 - 9 * (n - 1) + 18 * i + dx) * FIN) for i in range(n)], int((38 - dy0 / 2 + dy) * FIN)
    return [e for i in range(n) for e in ((AXE, CASE, i), (AXE, MX, x[i]), (AXE, MY, y))] + [(AXE, X, x[0]), (AXE, Y, y)]


if os.path.exists("/tmp/pave"):
    os.remove("/tmp/pave")
os.mkfifo("/tmp/pave"); os.chmod("/tmp/pave", 0o666)
time.sleep(2); print("PRET", flush=True); numero = 0
while True:
    for ligne in open("/tmp/pave"):
        quoi, *v = ligne.split(); n, dx, dy0 = (int(v[0]), float(v[1]), float(v[2])) if v else (1, 0, 0)
        dit(*(e for i in range(n) for e in ((AXE, CASE, i), (AXE, QUI, numero + i))), *ou(n, 0, 0), (CLE, TOUCHE, 1), (CLE, COMBIEN[n], 1)); numero += n
        for i in range(1, 41 if v else 3):
            dit(*ou(n, dx * i / 40, dy0 * i / 40))
        dit(*(e for i in range(n) for e in ((AXE, CASE, i), (AXE, QUI, -1))), (CLE, TOUCHE, 0), (CLE, COMBIEN[n], 0))
        print("FAIT", quoi, flush=True)
