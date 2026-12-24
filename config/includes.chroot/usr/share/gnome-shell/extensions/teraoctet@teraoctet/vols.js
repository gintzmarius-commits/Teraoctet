// Entre l'icône et la fenêtre : un seul mouvement, joué dans les deux sens.
// place : l'icône quitte le dock et devient la fenêtre. attrape : elle saute pour la lancer ou la rattraper.
// aspire : la fenêtre s'étire jusqu'à l'icône.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {Anim, borne, fige, lisse, reglages, vie} from './ressorts.js';

const SAUT = 74, BARRE = 34;
const L = .6, COL = 24;

// Peau de la fenêtre en vol : coins ronds, et fondu vers la couleur de l'icône.
// Le tampon d'un acteur de taille t couvre de -2 à t + 1.
const DECL = `
uniform vec2 taille;
uniform vec4 cadre;
uniform vec3 trait;
uniform vec4 haut;
uniform vec4 bas;
`;
const CODE = `
vec2 p = cogl_tex_coord_in[0].xy * (taille + 3.0) - 2.0;
vec4 c = cogl_color_out;
if (c.a > 0.0)
  c.rgb /= c.a;
float t = clamp((p.y - cadre.y) / cadre.w, 0.0, 1.0);
vec3 g = mix(haut.rgb, bas.rgb, t);
g = mix(g, vec3(1.0), haut.a * 0.34 * (1.0 - clamp(t / 0.16, 0.0, 1.0)));
g = mix(g, vec3(0.016, 0.063, 0.165), haut.a * 0.2 * clamp((t - 0.8) / 0.2, 0.0, 1.0));
float op = trait.z;
if (bas.a >= 0.0)
  op = smoothstep(0.2, 0.92, clamp(bas.a * 1.6 - 0.6 * (1.0 - t), 0.0, 1.0));
vec2 q = abs(p - cadre.xy - cadre.zw * 0.5) - cadre.zw * 0.5 + trait.x;
float d = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - trait.x;
float m = clamp(0.5 - d * trait.y, 0.0, 1.0);
if (haut.a < 0.0 && max(q.x, q.y) > trait.x)
  m = 1.0;
float a = mix(c.a, cogl_color_in.a, op) * m;
cogl_color_out = vec4(mix(c.rgb, g, op) * a, a);
`;

const Peau = GObject.registerClass(
class TeraoctetPeau extends Shell.GLSLEffect {
    _init() {
        super._init();
        this._ou = {};
        for (const n of ['taille', 'cadre', 'trait', 'haut', 'bas'])
            this._ou[n] = this.get_uniform_location(n);
    }

    vfunc_build_pipeline() {
        this.add_glsl_snippet(Cogl.SnippetHook.FRAGMENT, DECL, CODE, false);
    }

    regle(valeurs) {
        for (const n in valeurs)
            this.set_uniform_float(this._ou[n], valeurs[n].length, valeurs[n]);
        this.queue_repaint();
    }
});

// La fenêtre s'étire : le bas part le premier, le haut suit.
const Tuyau = GObject.registerClass(
class TeraoctetTuyau extends Clutter.DeformEffect {
    _init(vol) {
        super._init({x_tiles: 4, y_tiles: 24});
        this._vol = vol;
    }

    vfunc_deform_vertex(_l, _h, v) {
        const r = this._vol.rang(v.ty);
        v.x = r.x + (v.tx - .5) * r.l;
        v.y = r.y;
    }

    vfunc_modify_paint_volume() {
        return false;
    }
});

const cadreDe = f => {
    const r = f.get_frame_rect();
    return {x: r.x, y: r.y, w: r.width, h: r.height};
};
const pleine = f => f.is_fullscreen() || f.maximized_horizontally || f.maximized_vertically;

class Vol {
    constructor(vols, acteur, icone) {
        this.vols = vols;
        this.acteur = acteur;
        this.fen = acteur.meta_window;
        this.icone = icone;
        this.S = vols.dock.S;
        this.guet = null;
        this.vide = false;
        this.nu = false;
        this.asp = false;
        this.monte = true;
        this.pm = 1;

        this.ombre = new St.Widget({style_class: 'teraoctet-ombre', opacity: 0});
        this.tuyau = new Clutter.Actor();
        this.boite = new Clutter.Actor({clip_to_allocation: true});
        this.clone = new Clutter.Clone({source: acteur});
        this.boite.add_child(this.clone);
        this.tuyau.add_child(this.boite);
        this.peau = new Peau();
        this.boite.add_effect(this.peau);
        this.motif = icone.motif();
        this.motif.set_pivot_point(.5, .5);
        this.acteurs = [this.ombre, this.tuyau, this.motif];
        this.etage(vols.dessus);

        const {haut, bas} = icone.couleurs;
        this.haut = haut;
        this.bas = bas;
        this.mesure();
        this.an = new Anim({...this.B, r: this.rayon(), op: 1, uu: 0}, () => this.dessine());
        this.acteur.opacity = 0;
        this.mort = acteur.connect('destroy', () => this.abandonne());
    }

    etage(couche) {
        for (const a of this.acteurs) {
            a.get_parent()?.remove_child(a);
            couche.add_child(a);
        }
    }

    rayon() {
        return pleine(this.fen) ? 0 : reglages.settings.get_int('coins') * this.S;
    }

    mesure() {
        this.B = cadreDe(this.fen);
        this.W = this.B.w;
        this.H = this.B.h;
        this.boite.set_size(this.W, this.H);
        this.tuyau.set_size(this.W, this.H);
        this.ombre.set_size(this.W, this.H);
        this.clone.set_position(this.acteur.x - this.B.x, this.acteur.y - this.B.y);
        this.clone.set_size(this.acteur.width, this.acteur.height);
    }

    but() {
        return {...this.B, r: this.rayon()};
    }

    arrondi() {
        const n = this.vols.dock.forme;
        return this.icone.taille / 2 * (1 - .5 ** (1 / n)) / .2929;
    }

    // Le trajet du retour, le même pour réduire et pour ouvrir.
    versIcone() {
        const p = vie().close;
        return {def: p, x: [p[0] * .86, p[1]], y: [p[0], .8]};
    }

    posee(s, I) {
        return s.w.v < I.w + 4 * this.S && Math.abs(s.x.v - I.x) < 2 && Math.abs(s.y.v - I.y) < 7 * this.S;
    }

    // Aspirer : place et largeur d'une ligne de la fenêtre, v = 0 en haut, 1 en bas.
    rang(v) {
        const {B, I} = this, u = borne(this.an.s.uu.v, 0, 1);
        const p = borne(u * (1 + L) - L * (1 - v), 0, 1), y = v * B.h;
        const l = B.w + (COL * this.S - B.w) * (1 - (1 - p ** 1.5) ** 2.6);
        const c = B.w / 2, mx = I.x + I.w / 2 - B.x, my = I.y + I.h / 2 - B.y;
        return {l, x: c + (mx - c) * p * p * (3 - 2 * p), y: y + (my - y) * p ** 1.7};
    }

    dessine() {
        // La fenêtre a changé de place ou de taille pendant le vol : on vise la nouvelle.
        if (this.monte && !this.asp) {
            const n = cadreDe(this.fen);
            if (n.w && (n.x !== this.B.x || n.y !== this.B.y || n.w !== this.B.w || n.h !== this.B.h)) {
                this.mesure();
                this.an.va(this.but(), vie().move, () => this.finit());
                return;
            }
        }
        const s = this.an.s;
        if (this.asp) {
            const u = borne(s.uu.v, 0, 1);
            this.peau.regle({taille: [this.W, this.H], cadre: [0, 0, this.W, this.H], trait: [this.rayon(), 1, 0], haut: [...this.haut, 0], bas: [...this.bas, u]});
            this.tuyau.set_translation(this.B.x, this.B.y, 0);
            this.boite.set_translation(0, 0, 0);
            this.boite.set_scale(1, 1);
            this.effet.invalidate();
            this.motif.opacity = 0;
            this.ombre.set_translation(this.B.x, this.B.y, 0);
            this.ombre.set_scale(1, 1);
            this.ombre.opacity = this.rayon() ? 255 * (1 - lisse(u, 0, .3)) : 0;
            this.guet?.(u);
            return;
        }
        const x = s.x.v, y = s.y.v, w = Math.max(8, s.w.v), h = Math.max(8, s.h.v), i = this.icone.taille;
        const p = borne((w - i) / Math.max(1, this.W - i), 0, 1.2);
        const k = Math.max(w / this.W, h / this.H), cx = Math.max(0, (this.W - w / k) / 2);
        const petite = k < .52;
        if (this.petite && !petite)
            this.nette();
        this.petite = petite;
        const op = 1 - lisse(p / this.pm, .14, .92), g = this.nu ? 0 : 1 - lisse(p / this.pm, .02, .34);
        this.tuyau.set_translation(x - cx * k, y, 0);
        this.boite.set_scale(k, k);
        this.peau.regle({
            taille: [this.W, this.H], cadre: [cx, 0, w / k, h / k], trait: [Math.max(0, s.r.v) / k, k, op],
            haut: [...this.haut, g], bas: [...this.bas, -1],
        });
        const c = Math.min(w, h) * 1.03 * this.icone.part;
        this.motif.set_translation(x + w / 2 - this.motif.width / 2, y + h / 2 - this.motif.height / 2, 0);
        this.motif.set_scale(c / this.motif.width, c / this.motif.width);
        this.motif.opacity = 255 * g;
        this.ombre.set_translation(x, y, 0);
        this.ombre.set_scale(w / this.W, h / this.H);
        this.ombre.opacity = this.rayon() ? 255 * lisse(p, .03, .4) : 0;
        this.guet?.(w, p);
    }

    // Sous la moitié de sa taille, GNOME dessine la fenêtre depuis une image réduite, et les effets gardent
    // ce dessin tant que l'appli ne bouge pas : sans ça, elle peut rester floue une fois en place.
    nette() {
        this.acteur.queue_redraw();
        this.acteur.get_first_child()?.queue_redraw();
    }

    sansIcone(oui) {
        if (this.vide === oui)
            return;
        this.vide = oui;
        this.icone.absente(this, oui);
    }

    // Petit rebond à l'arrivée : la fenêtre dépasse d'environ 2 % puis se pose. Pas en plein écran.
    arrive() {
        if (pleine(this.fen) || fige()) {
            this.finit();
            return;
        }
        const s = this.an.s, v = .045 * 2 * Math.PI / vie().pose[0];
        s.w.q = v * this.B.w;
        s.h.q = v * this.B.h;
        s.x.q = -s.w.q / 2;
        s.y.q = -s.h.q / 2;
        this.an.va(this.but(), vie().pose, () => this.finit());
    }

    aspire(oui) {
        this.asp = oui;
        if (oui && !this.effet) {
            this.effet = new Tuyau(this);
            this.tuyau.add_effect(this.effet);
        } else if (!oui && this.effet) {
            this.tuyau.remove_effect(this.effet);
            this.effet = null;
        }
    }

    sort(neuve) {
        this._sort(neuve);
        if (this.mort)
            this.dessine();
    }

    _sort(neuve) {
        const p = vie().close, B = this.but(), a = this.icone.an, S = this.S;
        const I = this.I = {...this.icone.rect(), r: this.arrondi()};
        const trajet = this.vide ? 'place' : reglages.settings.get_string('trajet');
        this.monte = true;
        a.guet = null;
        if (this.asp) {
            a.va({y: 0, sc: 1}, [.3, .9]);
            this.guet = null;
            this.an.va({uu: 0}, [vie().open[0], 1], () => this.finit());
            return;
        }
        this.nu = trajet === 'attrape';
        // Elle part de l'icône telle qu'on la voit, survolée ou enfoncée.
        const part = () => {
            const r = this.icone.rectVu();
            this.an.pose({...r, r: this.arrondi() * r.w / I.w});
        };
        if (trajet === 'aspire' && neuve) {
            this.etage(this.vols.dessous);
            this.aspire(true);
            this.an.s.uu.v = 1;
            a.va({sc: 1.24, y: 0}, [.18, .8]);
            this.guet = u => {
                if (u < .6) {
                    this.guet = null;
                    a.va({sc: 1, y: 0}, [.4, .5]);
                }
            };
            this.an.rebours({uu: 0}, {uu: 1.14}, [p[0] * 1.2, 1], s => s.uu.v >= 1, () => {
                this.aspire(false);
                this.arrive();
            });
            return;
        }
        if (trajet === 'attrape') {
            const tombe = () => a.va({y: 0, sc: 1}, [.46, .5]);
            if (!neuve) {
                this.guet = null;
                tombe();
                this.an.va(B, p, () => this.finit());
                return;
            }
            this.etage(this.vols.dessous);
            this.montre(false);
            a.guet = y => {
                if (y > -SAUT * S * .82)
                    return;
                a.guet = null;
                this.montre(true);
                part();
                this.guet = (_w, q) => {
                    if (q > .3) {
                        this.guet = null;
                        tombe();
                    }
                };
                this.an.rebours(B, {...I, y: I.y - SAUT * S}, p, s => s.w.v < 72 * S, () => this.arrive());
            };
            a.va({y: -SAUT * S, sc: 1.25}, [.27, .7]);
            return;
        }
        this.etage(this.vols.dessus);
        if (neuve)
            part();
        this.sansIcone(true);
        this.guet = (_w, q) => {
            if (q > .42) {
                this.guet = null;
                this.sansIcone(false);
            }
        };
        if (neuve)
            this.an.rebours(B, I, this.versIcone(), s => this.posee(s, I), () => this.arrive());
        else
            this.an.va(B, this.versIcone(), () => this.finit());
    }

    rentre() {
        this._rentre();
        if (this.mort)
            this.dessine();
    }

    _rentre() {
        const p = vie().close, a = this.icone.an, S = this.S;
        const I = this.I = {...this.icone.rect(), r: this.arrondi()};
        const net = this.an.s.w.v > this.W * .9 && !this.vide;
        let trajet = this.asp ? 'aspire' : reglages.settings.get_string('trajet');
        // Encore en train de s'ouvrir : elle repart par où elle vient.
        if (this.vide || trajet === 'aspire' && !this.asp && !net)
            trajet = 'place';
        this.monte = false;
        this.nu = trajet === 'attrape';
        a.guet = null;
        this.montre(true);
        if (trajet === 'aspire') {
            this.etage(this.vols.dessous);
            this.aspire(true);
            let gorge = false;
            a.va({sc: .92, y: 0}, [.2, 1]);
            this.guet = u => {
                if (u > .58 && !gorge) {
                    gorge = true;
                    a.va({sc: 1.24, y: 0}, [.24, .75]);
                }
                if (u >= 1) {
                    this.finit();
                    a.va({sc: 1, y: 0}, [.4, .42]);
                }
            };
            this.an.va({uu: 1.14}, [p[0] * 1.2, 1], () => this.finit());
            return;
        }
        if (trajet === 'attrape') {
            this.etage(this.vols.dessous);
            a.va({y: -SAUT * S, sc: 1.25}, [.32, .7]);
            this.guet = w => {
                if (w >= 72 * S)
                    return;
                this.finit();
                a.s.sc.q = 2.4;
                a.va({y: 0, sc: 1}, [.46, .5]);
            };
            this.an.va({...I, y: I.y - SAUT * S}, p, () => this.finit());
            return;
        }
        // Elle se pose en gardant son élan : c'est l'icône qui finit le mouvement.
        const s = this.an.s;
        const pose = () => {
            const v = {sc: s.w.v / I.w, y: s.y.v - I.y}, q = {sc: s.w.q / I.w - 1.6, y: s.y.q};
            this.finit();
            for (const k in v) {
                a.s[k].v = v[k];
                a.s[k].q = q[k];
            }
            a.va({sc: 1, y: 0}, [.36, .5]);
        };
        this.etage(this.vols.dessus);
        this.sansIcone(true);
        this.guet = () => {
            if (this.posee(s, I))
                pose();
        };
        this.an.va(I, this.versIcone(), pose);
    }

    // Vers sa place dans « toutes les fenêtres », puis retour.
    versVue(but, depuisIcone) {
        this.guet = this.icone.an.guet = null;
        this.aspire(false);
        this.an.pose({uu: 0});
        this.sansIcone(false);
        this.monte = this.nu = false;
        this.montre(true);
        if (depuisIcone)
            this.an.pose({...this.icone.rectVu(), r: this.arrondi()});
        const i = this.icone.taille;
        this.pm = borne((but.w - i) / Math.max(1, this.W - i), .05, 1);
        this.an.va(but, vie().move);
        this.dessine();
    }

    quitteVue(choisie) {
        this.etage(this.vols.dessous);
        if (this.fen.minimized) {
            if (!choisie)
                this.rentre();
            return;
        }
        this.monte = true;
        this.an.va(this.but(), vie().move, () => this.finit());
    }

    montre(oui) {
        this.tuyau.visible = this.ombre.visible = this.motif.visible = oui;
    }

    finit() {
        this.vols.oublie(this);
        this.an.arrete();
        this.guet = null;
        if (this.vide)
            this.icone.absente(this, false, true);
        this.vide = false;
        if (this.mort)
            this.acteur.disconnect(this.mort);
        if (this.mort) {
            this.acteur.opacity = 255;
            this.nette();
        }
        this.mort = 0;
        for (const a of this.acteurs)
            a.destroy();
        this.acteurs = [];
    }

    // La fenêtre se ferme pendant le vol.
    abandonne() {
        this.mort = 0;
        const a = this.icone.an;
        a.guet = null;
        this.finit();
        if (a.s.y.to || a.s.sc.to !== 1)
            a.va({y: 0, sc: 1}, [.3, .9]);
    }
}

// Installeur, Steam… : leurs fenêtres n'ont que les coins du haut ronds, on arrondit ceux du bas.
class Coins {
    constructor(acteur) {
        this.fen = acteur.meta_window;
        this.peau = new Peau();
        this.surface = acteur.get_first_child();
        this.surface.add_effect(this.peau);
        this.fen.connectObject('size-changed', () => this.regle(), this);
        acteur.connectObject('destroy', () => this.fen.disconnectObject(this), this);
        this.regle();
    }

    regle() {
        const f = this.fen.get_frame_rect(), b = this.fen.get_buffer_rect(), S = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        this.peau.enabled = !pleine(this.fen);
        this.peau.regle({
            taille: [b.width, b.height], cadre: [f.x - b.x, f.y - b.y, f.width, f.height], trait: [reglages.settings.get_int('coins') * S, 1, 0],
            haut: [0, 0, 0, -1], bas: [0, 0, 0, -1],  // -1 : on garde l'ombre autour du cadre
        });
    }

    detruit() {
        this.fen.disconnectObject(this);
        this.surface.remove_effect(this.peau);
    }
}

// Rejoue une animation de GNOME avec une autre durée.
const retime = (acteur, duree, mode, plus = {}) => {
    acteur.ease = p => {
        delete acteur.ease;
        acteur.ease({...p, ...plus, duration: duree, mode});
    };
};

export class Vols {
    constructor(dock) {
        this.dock = dock;
        this.vols = new Map();
        this.prets = new Set();
        const couche = () => {
            const a = new Clutter.Actor();
            Main.uiGroup.add_child(a);
            return a;
        };
        this.dessous = couche();
        this.dessus = couche();
        Main.uiGroup.set_child_below_sibling(this.dessous, dock.acteur);
        Main.uiGroup.set_child_above_sibling(this.dessus, dock.acteur);

        const wm = Main.wm, base = wm._shouldAnimateActor;
        wm._shouldAnimateActor = (acteur, types) => {
            const oui = base.call(wm, acteur, types);
            if (!oui)
                return false;
            const pile = new Error().stack;
            if (pile.includes('_destroyWindow@')) {
                this.vols.get(acteur)?.abandonne();
                if (acteur.meta_window.window_type === Meta.WindowType.NORMAL)
                    retime(acteur, 190, Clutter.AnimationMode.EASE_OUT_QUAD, {scale_x: .88, scale_y: .88});
                return true;
            }
            if (acteur.meta_window.window_type !== Meta.WindowType.NORMAL)
                return true;
            if (pile.includes('_sizeChangeWindow@'))
                return !this.vols.has(acteur);
            if (fige() || !this.dock.present || !this._icone(acteur.meta_window))
                return true;
            this.prets.add(acteur);
            return false;
        };

        this.coins = new Map();
        for (const a of global.get_window_actors())
            this._arrondit(a);
        const gwm = this.gwm = global.window_manager;
        this.ids = [
            gwm.connect('map', (_g, a) => {
                this._arrondit(a);
                this._part(a, true);
            }),
            gwm.connect('unminimize', (_g, a) => this._part(a, false)),
            gwm.connect('minimize', (_g, a) => {
                if (!this.prets.delete(a))
                    return;
                const icone = this._icone(a.meta_window);
                (this.vols.get(a) ?? this._vol(a, icone)).rentre();
            }),
            gwm.connect('size-change', (_g, a) => {
                if (!a.__animationInfo)
                    return;
                const m = Clutter.AnimationMode.EASE_OUT_QUINT;
                retime(a.__animationInfo.clone, 380, m);
                retime(a, 380, m);
            }),
        ];
    }

    _arrondit(a) {
        const f = a.meta_window;
        if (f.get_client_type() !== Meta.WindowClientType.X11 || !f.decorated || !a.get_first_child() || this.coins.has(a))
            return;
        this.coins.set(a, new Coins(a));
        a.connectObject('destroy', () => this.coins.delete(a), this);
    }

    _icone(fen) {
        if (fen.skip_taskbar)
            return null;
        const app = Shell.WindowTracker.get_default().get_window_app(fen);
        return app ? this.dock.icone(app) : null;
    }

    _vol(acteur, icone) {
        const v = new Vol(this, acteur, icone);
        this.vols.set(acteur, v);
        return v;
    }

    _part(acteur, neuve) {
        if (!this.prets.delete(acteur))
            return;
        const f = acteur.meta_window;
        if (neuve)
            this._degage(f);
        const deja = this.vols.get(acteur);
        if (deja)
            deja.sort(false);
        else
            this._vol(acteur, this._icone(f)).sort(true);
    }

    // Une fenêtre neuve ne passe pas sous le dock si elle tient au-dessus.
    _degage(f) {
        if (pleine(f) || f.get_monitor() !== Main.layoutManager.primaryIndex)
            return;
        const r = f.get_frame_rect(), S = this.dock.S, haut = Main.layoutManager.primaryMonitor.y + (BARRE + 8) * S;
        const bas = this.dock.haut - 10 * S;
        if (r.height && r.y + r.height > bas && r.height <= bas - haut)
            f.move_frame(false, r.x, Math.round(bas - r.height));
    }

    vue(f, couche, but) {
        const a = f.get_compositor_private(), icone = this._icone(f), deja = this.vols.get(a);
        if (!icone)
            return null;
        const v = deja ?? this._vol(a, icone);
        v.etage(couche);
        v.versVue(but, !deja && f.minimized);
        return v;
    }

    rend(v, choisie) {
        if (this.vols.has(v.acteur))
            v.quitteVue(choisie);
    }

    oublie(vol) {
        this.vols.delete(vol.acteur);
    }

    detruit() {
        for (const v of [...this.vols.values()])
            v.finit();
        for (const id of this.ids)
            this.gwm.disconnect(id);
        delete Main.wm._shouldAnimateActor;
        for (const [a, c] of this.coins) {
            a.disconnectObject(this);
            c.detruit();
        }
        this.dessous.destroy();
        this.dessus.destroy();
    }
}
