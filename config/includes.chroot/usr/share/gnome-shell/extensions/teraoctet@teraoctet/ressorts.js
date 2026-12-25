// Les ressorts : chaque valeur garde sa vitesse, donc tout peut changer de direction en route.
import Clutter from 'gi://Clutter';
import St from 'gi://St';

// [réponse en secondes, amortissement]
// pose : la fin d'une ouverture. fond : la fin d'un retour dans l'icône.
const VIE = {
    calme: {open: [.62, 1], close: [.6, 1], move: [.58, 1], ui: [.52, 1], pose: [.42, 1], fond: [.4, .85]},
    fluide: {open: [.42, .88], close: [.44, .94], move: [.42, .86], ui: [.38, .86], pose: [.34, .8], fond: [.36, .6]},
    rebond: {open: [.46, .66], close: [.44, .9], move: [.48, .62], ui: [.46, .6], pose: [.4, .66], fond: [.42, .48]},
};
export const reglages = {settings: null};
export const vie = () => VIE[reglages.settings?.get_string('caractere')] ?? VIE.fluide;
export const fige = () => !St.Settings.get().enable_animations;
export const borne = (v, a, b) => Math.max(a, Math.min(b, v));
export const lisse = (v, a, b) => {
    v = borne((v - a) / (b - a), 0, 1);
    return v * v * (3 - 2 * v);
};

const PAS = .004;
const actifs = new Set();
let horloge = null;

class Ressort {
    constructor(v) {
        this.v = this.to = v;
        this.q = 0;
        this.regle([.38, .86]);
    }

    regle([t, z]) {
        const w = 2 * Math.PI / t;
        this.k = w * w;
        this.c = 2 * z * w;
    }

    avance(h) {
        this.q += (-this.k * (this.v - this.to) - this.c * this.q) * h;
        this.v += this.q * h;
    }
}

function battement() {
    const dt = Math.min(34, horloge.get_delta()) / 1000 / St.Settings.get().slow_down_factor;
    const n = Math.max(1, Math.ceil(dt / PAS));
    for (const a of [...actifs]) {
        if (!actifs.has(a))
            continue;
        try {
            a.avance(dt, n);
        } catch (e) {
            actifs.delete(a);
            logError(e, 'Teraoctet : animation');
        }
    }
    if (!actifs.size)
        arrete();
}

function arrete() {
    if (!horloge?.is_playing())
        return;
    horloge.stop();
    global.compositor.enable_unredirect();
}

function demarre() {
    if (!horloge) {
        horloge = new Clutter.Timeline({actor: global.stage, duration: 3600000, repeat_count: -1});
        horloge.connect('new-frame', battement);
    }
    if (horloge.is_playing())
        return;
    // Une appli en plein écran s'affiche sans passer par le bureau : pas pendant un mouvement.
    global.compositor.disable_unredirect();
    horloge.start();
}

export function toutArreter() {
    actifs.clear();
    arrete();
    horloge = null;
}

export class Anim {
    constructor(valeurs, dessin) {
        this.s = {};
        for (const k in valeurs)
            this.s[k] = new Ressort(valeurs[k]);
        this.dessin = dessin;
        this.film = null;
        this.fin = null;
    }

    get active() {
        return actifs.has(this);
    }

    va(buts, profil = vie().ui, fin = null) {
        if (!this.active && !fin && Object.keys(buts).every(k => this.s[k].v === buts[k] && this.s[k].to === buts[k]))
            return;
        this.film = null;
        for (const k in buts) {
            this.s[k].to = buts[k];
            this.s[k].regle(Array.isArray(profil) ? profil : profil[k] ?? profil.def);
        }
        this.fin = fin;
        if (fige()) {
            this.pose(buts);
            this._finir();
            return;
        }
        this._lance();
    }

    // Calcule le trajet « haut vers bas » jusqu'à ce que assez() dise stop, puis le joue de la fin vers le début.
    // Dès que relais() dit oui, un ressort prend la suite avec le même élan : l'arrivée ne marque aucun temps d'arrêt.
    rebours(haut, bas, profil, assez, fin = null, relais = null, suite = null) {
        if (fige()) {
            this.pose(haut);
            fin?.();
            return;
        }
        const m = {}, film = [];
        for (const k in bas) {
            m[k] = new Ressort(haut[k]);
            m[k].to = bas[k];
            m[k].regle(Array.isArray(profil) ? profil : profil[k] ?? profil.def);
        }
        do {
            const p = {};
            for (const k in m) {
                p[k] = [m[k].v, -m[k].q];
                m[k].avance(PAS);
            }
            film.push(p);
        } while (!assez(m) && film.length < 500);
        film.reverse();
        this.film = {p: film, t: 0, d: {}, relais, suite};
        for (const k in m) {
            this.film.d[k] = this.s[k].v - film[0][k][0];
            this.s[k].to = haut[k];
        }
        this.fin = fin;
        this._lance();
    }

    _projette(dt) {
        const {p, d} = this.film;
        const i = (this.film.t += dt) / PAS, n = Math.floor(i);
        if (n >= p.length - 1) {
            this.film = null;
            return true;
        }
        for (const k in d) {
            const a = p[n][k], b = p[n + 1][k];
            this.s[k].v = a[0] + (b[0] - a[0]) * (i - n) + d[k] * (1 - lisse(i / p.length, 0, .35));
            this.s[k].q = a[1];
        }
        if (this.film.relais?.(this.s)) {
            for (const k in d)
                this.s[k].regle(this.film.suite);
            this.film = null;
        }
        return false;
    }

    avance(dt, n) {
        let repos = true;
        if (this.film) {
            repos = this._projette(dt);
        } else {
            for (const k in this.s) {
                const s = this.s[k], e = k.length > 1 ? .002 : .25;
                for (let i = 0; i < n; i++)
                    s.avance(dt / n);
                if (Math.abs(s.v - s.to) > e || Math.abs(s.q) > e * 12)
                    repos = false;
            }
        }
        if (!repos) {
            this.dessin(this.s);
            return;
        }
        for (const k in this.s) {
            this.s[k].v = this.s[k].to;
            this.s[k].q = 0;
        }
        actifs.delete(this);
        const f = this.fin;
        this.fin = null;
        this.dessin(this.s);
        // Le dernier dessin a pu relancer un mouvement : la fin est alors la sienne.
        if (!this.active)
            f?.();
    }

    pose(buts) {
        this.film = null;
        for (const k in buts) {
            this.s[k].v = this.s[k].to = buts[k];
            this.s[k].q = 0;
        }
        this.dessin(this.s);
    }

    arrete() {
        this.fin = null;
        actifs.delete(this);
    }

    _lance() {
        actifs.add(this);
        demarre();
    }

    _finir() {
        const f = this.fin;
        this.fin = null;
        f?.();
    }
}
