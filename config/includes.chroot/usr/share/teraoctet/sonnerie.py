#!/usr/bin/env python3
"""La sonnerie des alarmes, calculee ici : quatre notes de cloche, puis un silence. Elle n'est a personne d'autre."""
import array, math, os, sys, wave

T = 32000
N = array.array("h", bytes(2 * int(2.6 * T)))
for debut, hauteur, force in ((0, 659.26, .8), (.16, 830.61, .8), (.32, 987.77, .85), (.48, 1318.51, 1)):
    for i in range(int(1.5 * T)):
        t = i / T
        # Une cloche : la note, ses deux voisines du dessus qui s'eteignent plus vite, et une attaque sans claquement.
        v = math.sin(6.28319 * hauteur * t) * math.exp(-3.4 * t) + .34 * math.sin(6.28319 * 2.01 * hauteur * t) * math.exp(-6 * t) + .16 * math.sin(6.28319 * 3.9 * hauteur * t) * math.exp(-11 * t)
        k = int(debut * T) + i
        N[k] = max(-32767, min(32767, N[k] + int(8200 * force * min(1, t / .004) * v)))
ici = sys.argv[1] if len(sys.argv) > 1 else "/usr/share/sounds/teraoctet"
os.makedirs(ici, exist_ok=True)
with wave.open(ici + "/alarme.wav", "wb") as w:
    w.setparams((1, 2, T, 0, "NONE", ""))
    w.writeframes(N.tobytes())
