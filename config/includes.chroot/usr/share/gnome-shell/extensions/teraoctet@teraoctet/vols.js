// Entre l'icône et la fenêtre : un seul mouvement, joué dans les deux sens.
// place : l'icône quitte le dock et devient la fenêtre. attrape : elle saute pour la lancer ou la rattraper.
// aspire : la fenêtre s'étire jusqu'à l'icône.
// Au clic, le mouvement part tout de suite avec une fenêtre d'attente ; la vraie prend sa place dès qu'elle est prête.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

import {LEGER, PARTAGE, android, cachee, image} from './outils.js';
import {Anim, borne, fige, lisse, reglages, vie} from './ressorts.js';

const SAUT = 74, BARRE = 34;
const L = .6, COL = 24;
const SIGNE = 84, PATIENCE = 20;
const patience = id => id.startsWith('waydroid.') ? 90 : PATIENCE;  // Android démarre avec sa première appli
const FEUX = ['#ff5f57', '#febc2e', '#28c840'];

// Peau de la fenêtre en vol : coins ronds, et fondu vers la couleur de l'icône.
// Le tampon d'un acteur de taille t couvre de -2 à t + 1.
const DECL = `
uniform vec2 taille;
uniform vec4 cadre;
uniform vec4 trait;
uniform vec4 haut;
uniform vec4 bas;
uniform sampler2D tex;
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
m = mix(m, 1.0, trait.w);
float a = mix(c.a, cogl_color_in.a, op) * m;
cogl_color_out = vec4(mix(c.rgb, g, op) * a, a);
// Dans le coin qu'on vient d'arrondir, l'ombre d'à côté continue.
if (haut.a < 0.0 && m < 1.0) {
  vec2 b = trait.x + 1.0 - q, v = sign(p - cadre.xy - cadre.zw * 0.5);
  p += b.x < b.y ? vec2(v.x * b.x, 0.0) : vec2(0.0, v.y * b.y);
  cogl_color_out += texture2D(tex, (p + 2.0) / (taille + 3.0)) * cogl_color_in.a * (1.0 - m);
}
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
    // acteur : la fenêtre. attente : l'appli qui se charge et la place qu'on lui prévoit, quand la fenêtre n'existe pas encore.
    constructor(vols, acteur, icone, attente = null) {
        this.vols = vols;
        this.acteur = null;
        this.fen = null;
        this.icone = icone;
        this.S = vols.dock.S;
        this.app = attente?.app ?? null;
        this.guet = null;
        this.vide = false;   // l'icône a quitté le dock
        this.colle = false;  // l'icône et la fenêtre ne font qu'un
        this.loin = false;   // partie d'ailleurs que du dock
        this.nu = false;
        this.asp = false;
        this.vue = false;
        this.fond = false;
        this.monte = true;
        this.pm = 1;
        this.cv = 0;
        this.mort = 0;
        this.neuve = !!attente;

        this.ombre = new St.Widget({style_class: 'teraoctet-ombre', opacity: 0});
        this.tuyau = new Clutter.Actor();
        this.boite = new Clutter.Actor({clip_to_allocation: true});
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
        if (attente) {
            this.B = attente.B;
            this.plein = attente.plein;
            this._attente();
        } else {
            this._prend(acteur);
        }
        this.mesure();
        this.an = new Anim({...this.B, r: this.rayon(), uu: 0}, () => this.dessine());
    }

    get vivant() {
        return this.acteurs.length > 0;
    }

    _prend(acteur) {
        this.acteur = acteur;
        this.fen = acteur.meta_window;
        this.clone = new Clutter.Clone({source: acteur});
        this.boite.insert_child_at_index(this.clone, 0);
        acteur.opacity = 0;
        this.mort = acteur.connect('destroy', () => this.abandonne());
    }

    // La fenêtre d'attente : la même que les nôtres, avec l'icône de l'appli au milieu.
    _attente() {
        const S = this.S, c = this.cache = new St.Widget({style_class: 'teraoctet-attente', reactive: true});
        c.style = `border-radius: ${this.plein ? 0 : reglages.settings.get_int('coins')}px;`;
        FEUX.forEach((f, i) => c.add_child(new St.Widget({
            style_class: 'teraoctet-feu', style: `background-color: ${f};`, x: (19 + 22 * i) * S, y: 21 * S, width: 14 * S, height: 14 * S,
        })));
        this.signe = image(this.icone.source, SIGNE);
        this.signe.set_pivot_point(.5, .5);
        c.add_child(this.signe);
        c.connect('button-press-event', (_c, e) => {
            const [, x, y] = c.transform_stage_point(...e.get_coords());
            if (y < 48 * S && x < 52 * S)
                this.vols.annule(this);
            return Clutter.EVENT_STOP;
        });
        this.boite.add_child(c);
        this.cv = 1;
        this.voile = new Anim({cv: 1}, s => {
            this.cv = borne(s.cv.v, 0, 1);
            this.dessine();
        });
    }

    // L'appli est prête : sa fenêtre apparaît dans celle d'attente, sans arrêter le mouvement.
    adopte(acteur) {
        const A = this.B, p = this.plein;
        this.signe.remove_all_transitions();
        this.cache.reactive = false;
        this._prend(acteur);
        this.mesure();
        const B = this.B, pareil = A.x === B.x && A.y === B.y && A.w === B.w && A.h === B.h && p === this.plein;
        this.voile.va({cv: 0}, [.26, 1], () => {
            this.cache.destroy();
            this.cache = this.signe = null;
            if (this.monte && !this.an.active)
                this.finit();
        });
        if (!this.monte)
            this.sort(false);
        else if (!pareil && !this.asp)
            this.an.va(this.but(), this.an.active ? this.pose : vie().move, () => this.arrivee());
        this.dessine();
    }

    // La fenêtre d'une appli Android est grande comme l'écran, transparente autour : on ne peut pas la faire voler.
    // Celle d'attente, déjà à la bonne place, s'efface devant elle.
    cede() {
        this.an.arrete();
        this.voile.arrete();
        for (const a of this.acteurs)
            a.ease({opacity: 0, delay: 250, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_QUAD, onComplete: () => a === this.tuyau && this.abandonne()});
    }

    // Une appli lente : son icône respire doucement.
    respire() {
        if (LEGER || !this.signe)
            return;
        this.signe.ease({opacity: 130, duration: 750, delay: 700, autoReverse: true, repeatCount: -1, mode: Clutter.AnimationMode.EASE_IN_OUT_SINE});
    }

    arrivee() {
        if (!this.fen)
            this.respire();
        else if (!this.cache)
            this.finit();
    }

    etage(couche) {
        for (const a of this.acteurs) {
            a.get_parent()?.remove_child(a);
            couche.add_child(a);
        }
    }

    rayon() {
        return this.plein ? 0 : reglages.settings.get_int('coins') * this.S;
    }

    mesure() {
        const avant = this.W;
        if (this.fen) {
            this.B = cadreDe(this.fen);
            this.plein = pleine(this.fen);
        }
        this.W = this.B.w;
        this.H = this.B.h;
        // Déjà blanche, elle le reste quand la vraie fenêtre est plus grande que prévu.
        const i = this.icone.taille;
        if (avant && this.W > i && avant > i)
            this.pm = Math.min(1, this.pm * (avant - i) / (this.W - i));
        this.tuyau.set_size(this.W, this.H);
        this.ombre.set_size(this.W, this.H);
        if (this.cache) {
            // Elle garde son échelle : son contenu ne saute pas quand la vraie fenêtre a une autre taille.
            const e = this.ec = (this.ec ?? 1) * (avant ? this.W / avant : 1);
            this.cache.set_scale(e, e);
            this.cache.set_size(this.W / e, this.H / e);
            this.signe.set_position((this.W / e - this.signe.width) / 2, (this.H / e - this.signe.height) / 2);
        }
        this.marges();
    }

    // La boîte prend toute la fenêtre, ombre comprise ; pour l'étirer, le cadre seul.
    marges() {
        const a = this.acteur, {x, y} = this.B, large = a && !this.asp;
        this.tampon = a && [a.x, a.y, a.width, a.height];
        this.mx = large ? x - a.x : 0;
        this.my = large ? y - a.y : 0;
        this.BW = large ? a.width : this.W;
        this.BH = large ? a.height : this.H;
        this.boite.set_size(this.BW, this.BH);
        this.clone?.set_position(a.x - x + this.mx, a.y - y + this.my);
        this.clone?.set_size(a.width, a.height);
        this.cache?.set_position(this.mx, this.my);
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

    // Là où l'icône se trouve en ce moment : la fenêtre la suit si le dock bouge ou si elle saute.
    vise() {
        const I = this.I = {...this.icone.repos(), r: this.arrondi()}, {y, sc} = this.icone.an.s;
        if (this.nu) {
            I.x -= I.w * (sc.v - 1) / 2;
            I.y += y.v - I.h * (sc.v - 1) / 2;
            I.w = I.h = I.w * sc.v;
        }
        for (const k in I)
            this.an.s[k].to = I[k];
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
        if (this.monte && !this.asp && this.fen) {
            const n = cadreDe(this.fen);
            if (n.w && (n.x !== this.B.x || n.y !== this.B.y || n.w !== this.B.w || n.h !== this.B.h)) {
                this.mesure();
                this.an.va(this.but(), this.an.active ? this.pose : vie().move, () => this.arrivee());
                return;
            }
        }
        // Une fenêtre active a une plus grande ombre : son image change de taille en route, pas son cadre.
        const a = this.acteur, t = this.tampon;
        if (a && (a.x !== t[0] || a.y !== t[1] || a.width !== t[2] || a.height !== t[3]))
            this.marges();
        const s = this.an.s, cache = this.cache;
        if (cache)
            cache.opacity = 255 * this.cv;
        if (this.asp && this.monte && s.uu.v <= 0) {
            this.arrive();
            return;
        }
        if (this.asp) {
            const u = borne(s.uu.v, 0, 1);
            if (cache)
                this.signe.set_scale(1, 1);
            this.peau.regle({taille: [this.W, this.H], cadre: [0, 0, this.W, this.H], trait: [this.rayon(), 1, 0, 0], haut: [...this.haut, 0], bas: [...this.bas, u]});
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
        if (!this.monte && !this.vue)
            this.vise();
        const x = s.x.v, y = s.y.v, w = Math.max(8, s.w.v), h = Math.max(8, s.h.v), i = this.icone.taille;
        const p = borne((w - i) / Math.max(1, this.W - i), 0, 1.2), z = Math.min(w, h) / i;
        const k = Math.max(w / this.W, h / this.H), cx = Math.max(0, (this.W - w / k) / 2);
        // Tout près de la taille de l'icône, la peau s'efface : dessous, c'est la vraie icône, à la même place.
        const f = this.loin ? 1 : lisse(z / (this.nu ? this.icone.an.s.sc.v : 1), 1.04, 1.6);
        this._colle(x + w / 2, y + h / 2, z, f);
        if (!this.monte && !this.vue && !this.nu && !this.fond && w < 2.1 * i) {
            this.fond = true;
            for (const c of ['x', 'y', 'w', 'h', 'r'])
                s[c].regle(vie().fond);
        }
        const petite = k < .52;
        if (this.petite && !petite)
            this.nette();
        this.petite = petite;
        const op = 1 - lisse(p / this.pm, .14, .92), g = this.nu ? 0 : 1 - lisse(p / this.pm, .02, .34);
        // En place, on montre la fenêtre entière avec sa propre ombre : la vraie lui succède sans que rien change.
        const vraie = this.fen ? lisse(p, .92, 1) * (1 - this.cv) : 0;
        this.tuyau.opacity = 255 * f;
        this.tuyau.set_translation(x - (cx + this.mx) * k, y - this.my * k, 0);
        this.boite.set_scale(k, k);
        this.peau.regle({
            taille: [this.BW, this.BH], cadre: [cx + this.mx, this.my, w / k, h / k], trait: [Math.max(0, s.r.v) / k, k, op, vraie],
            haut: [...this.haut, g], bas: [...this.bas, -1],
        });
        // Fenêtre d'attente : l'icône reste au centre, son fond s'étend autour d'elle.
        if (cache) {
            const t = borne(Math.min(w, h), 1, SIGNE * this.S) / (SIGNE * this.S * k * this.ec);
            this.signe.set_scale(t, t);
        }
        const c = Math.min(w, h) * 1.03 * this.icone.part;
        this.motif.set_translation(x + w / 2 - this.motif.width / 2, y + h / 2 - this.motif.height / 2, 0);
        this.motif.set_scale(c / this.motif.width, c / this.motif.width);
        this.motif.opacity = cache || this.app && this.monte ? 0 : 255 * g * f;
        this.ombre.set_translation(x, y, 0);
        this.ombre.set_scale(w / this.W, h / this.H);
        this.ombre.opacity = this.rayon() ? 255 * lisse(p, .03, .4) * (1 - vraie) : 0;
        this.guet?.(w, p);
    }

    // L'icône part avec la fenêtre, puis revient avec elle : c'est toujours elle qu'on voit au début et à la fin.
    _colle(cx, cy, z, f) {
        if (this.monte && this.colle && f >= 1) {
            this.decolle();
            this.sansIcone(true, true);
        } else if (!this.monte && !this.colle && this.vide && z < 1.7) {
            this.sansIcone(false, true);
            this.colle = true;
        }
        if (this.colle)
            this.icone.suit(this, cx, cy, z);
    }

    decolle() {
        this.colle = false;
        this.icone.lache(this);
    }

    // Sous la moitié de sa taille, GNOME dessine la fenêtre depuis une image réduite, et les effets gardent
    // ce dessin tant que l'appli ne bouge pas : sans ça, elle peut rester floue une fois en place.
    nette() {
        this.acteur?.queue_redraw();
        this.acteur?.get_first_child()?.queue_redraw();
    }

    sansIcone(oui, net = false) {
        if (this.vide === oui)
            return;
        this.vide = oui;
        this.icone.absente(this, oui, net);
    }

    // Petit rebond à l'arrivée : la fenêtre dépasse d'environ 2 % puis se pose. Pas en plein écran.
    get pose() {
        const p = vie().pose;
        return this.plein ? [p[0], 1] : p;
    }

    // Le film du retour joué à l'envers, puis un ressort qui garde l'élan : un seul geste jusqu'au bout.
    _ouvre(B, I, profil, assez) {
        this.an.rebours(B, I, profil, assez, () => this.arrivee(), s => s.w.v >= I.w + .8 * (B.w - I.w), this.pose);
    }

    // Aspirer : la fenêtre finit de se déplier, et son élan l'emporte un peu plus loin.
    arrive() {
        this.aspire(false);
        const s = this.an.s, v = this.plein ? 0 : .047 * 2 * Math.PI / vie().pose[0];
        this.an.pose({...this.but(), uu: 0});
        s.w.q = v * this.B.w;
        s.h.q = v * this.B.h;
        s.x.q = -s.w.q / 2;
        s.y.q = -s.h.q / 2;
        this.an.va(this.but(), this.pose, () => this.arrivee());
    }

    aspire(oui) {
        if (this.asp === oui)
            return;
        this.asp = oui;
        this.marges();
        this.tuyau.opacity = 255;
        if (oui && !this.effet) {
            this.effet = new Tuyau(this);
            this.tuyau.add_effect(this.effet);
        } else if (!oui && this.effet) {
            this.tuyau.remove_effect(this.effet);
            this.effet = null;
        }
    }

    // neuve : elle part de l'icône ; sinon elle rebrousse chemin. depuis : l'endroit d'où elle part, hors du dock.
    sort(neuve, depuis = null) {
        this._sort(neuve, depuis);
        if (this.vivant)
            this.dessine();
    }

    _sort(neuve, depuis) {
        this.vols.dock.raccompagne(this);
        const p = vie().close, B = this.but(), a = this.icone.an, S = this.S;
        const I = this.I = {...depuis ?? this.icone.rect(), r: this.arrondi()};
        const trajet = depuis || this.vide || this.colle ? 'place' : reglages.settings.get_string('trajet');
        this.monte = true;
        this.vue = this.fond = false;
        this.icone.guet = null;
        if (this.asp) {
            a.va({y: 0, sc: 1}, [.3, .9]);
            this.guet = null;
            this.an.va({uu: 0}, this.pose);
            return;
        }
        this.nu = trajet === 'attrape';
        if (depuis) {
            this.loin = true;
            I.r *= I.w / this.icone.taille;
            this.etage(this.vols.dessus);
            this.an.pose(I);
            this._ouvre(B, I, this.versIcone(), s => s.w.v < I.w + 4 * S);
            return;
        }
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
            this.an.rebours({uu: 0}, {uu: 1.14}, [p[0] * 1.2, 1], s => s.uu.v >= 1, null, s => s.uu.v < .3, [vie().pose[0], .7]);
            return;
        }
        if (trajet === 'attrape') {
            const tombe = () => a.va({y: 0, sc: 1}, [.46, .5]);
            if (!neuve) {
                this.guet = null;
                tombe();
                this.an.va(B, p, () => this.arrivee());
                return;
            }
            this.etage(this.vols.dessous);
            this.montre(false);
            this.icone.guet = y => {
                if (y > -SAUT * S * .82)
                    return;
                this.icone.guet = null;
                this.montre(true);
                part();
                this.guet = (_w, q) => {
                    if (q > .3) {
                        this.guet = null;
                        tombe();
                    }
                };
                this._ouvre(B, {...I, y: I.y - SAUT * S}, p, s => s.w.v < 72 * S);
            };
            a.va({y: -SAUT * S, sc: 1.25}, [.27, .7]);
            return;
        }
        this.etage(this.vols.dessus);
        if (neuve) {
            this.colle = true;
            part();
        }
        this.guet = (_w, q) => {
            if (q > .42) {
                this.guet = null;
                this.sansIcone(false);
            }
        };
        if (neuve)
            this._ouvre(B, I, this.versIcone(), s => this.posee(s, I));
        else
            this.an.va(B, vie().open, () => this.arrivee());
    }

    rentre() {
        this._rentre();
        if (this.vivant)
            this.dessine();
    }

    _rentre() {
        this.vols.dock.accueille(this);
        const p = vie().close, a = this.icone.an, S = this.S;
        const I = this.I = {...this.icone.rect(), r: this.arrondi()};
        const net = this.an.s.w.v > this.W * .9 && !this.vide;
        let trajet = this.asp ? 'aspire' : reglages.settings.get_string('trajet');
        // Encore en train de s'ouvrir : elle repart par où elle vient.
        if (this.vide || this.colle || trajet === 'aspire' && !this.asp && !net)
            trajet = 'place';
        this.monte = this.vue = this.fond = this.loin = false;
        this.nu = trajet === 'attrape';
        this.icone.guet = null;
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
            // L'icône saute à sa rencontre, la prend, et retombe avec elle.
            a.va({y: -SAUT * S, sc: 1.25}, [.32, .7]);
            let prise = false;
            const s = this.an.s, tient = () => {
                prise = true;
                for (const c of ['x', 'y', 'w', 'h', 'r'])
                    s[c].regle([.2, .9]);
                a.s.y.q += borne(s.y.q * .25, 0, 400 * S);
                a.va({y: 0, sc: 1}, [.46, .5]);
            };
            this.guet = w => {
                const t = this.icone.taille * a.s.sc.v;
                if (!prise && w < 1.7 * t)
                    tient();
                if (w < 1.05 * t)
                    this.finit();
            };
            this.an.va(I, p, () => {
                if (!prise)
                    tient();
                this.finit();
            });
            return;
        }
        // Elle se pose en gardant son élan, et l'icône finit le mouvement avec elle.
        this.etage(this.vols.dessus);
        if (!this.colle)
            this.sansIcone(true);
        this.guet = null;
        this.an.va(I, this.versIcone(), () => this.finit());
    }

    // Vers sa place dans « toutes les fenêtres », puis retour.
    versVue(but, depuisIcone) {
        this.guet = this.icone.guet = null;
        this.aspire(false);
        this.vue = true;
        this.an.pose({uu: 0});
        if (this.colle)
            this.decolle();
        this.sansIcone(false);
        this.monte = this.nu = this.loin = false;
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
        this.vue = false;
        this.an.va(this.but(), vie().move, () => this.arrivee());
    }

    montre(oui) {
        this.tuyau.visible = this.ombre.visible = this.motif.visible = oui;
    }

    finit() {
        this.vols.oublie(this);
        this.vols.dock.raccompagne(this);
        this.an.arrete();
        this.voile?.arrete();
        this.guet = null;
        if (this.vide)
            this.icone.absente(this, false, true);
        this.vide = false;
        this.decolle();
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
        this.cache = this.signe = null;
    }

    // La fenêtre se ferme pendant le vol.
    abandonne() {
        this.mort = 0;
        const a = this.icone.an;
        this.icone.guet = null;
        this.finit();
        if (a.s.y.to || a.s.sc.to !== 1)
            a.va({y: 0, sc: 1}, [.3, .9]);
    }
}

// Ces applis dessinent leur propre barre, sans réglage pour l’enlever. Telegram a déjà ses boutons à gauche : on pose
// les couleurs dessus. Discord les a à droite : on lui en donne de vrais.
const BOUTONS = {TelegramDesktop: {x: 18, y: 12, pas: 36}, 'com.discordapp.Discord': {x: 24, y: 17, pas: 22, vrais: true}};
const GESTES = [
    f => f.delete(global.get_current_time()),
    f => f.minimize(),
    f => f[pleine(f) ? 'unmaximize' : 'maximize'](Meta.MaximizeFlags.BOTH),
];

// Les applis venues d’ailleurs ont des coins carrés, ou ronds en haut seulement : on arrondit tout.
class Coins {
    constructor(acteur) {
        this.fen = acteur.meta_window;
        this.peau = new Peau();
        this.surface = acteur.get_first_child();
        this.surface.add_effect(this.peau);
        const b = !this.fen.decorated && BOUTONS[this.fen.get_wm_class()];
        this.feux = b ? FEUX.map((f, i) => {
            const w = new St.Button({style_class: 'teraoctet-feu', style: `background-color: ${f};`, width: 14, height: 14, reactive: !!b.vrais});
            w.connect('clicked', () => GESTES[i](this.fen));
            w.decalage = [b.x - 7 + b.pas * i, b.y - 7];
            acteur.add_child(w);
            return w;
        }) : [];
        this.fen.connectObject('size-changed', () => this.regle(), this);
        acteur.connectObject('destroy', () => this.fen.disconnectObject(this), this);
        this.regle();
    }

    regle() {
        const f = this.fen.get_frame_rect(), b = this.fen.get_buffer_rect(), S = St.ThemeContext.get_for_stage(global.stage).scale_factor;
        this.peau.enabled = !pleine(this.fen);
        for (const w of this.feux) {
            w.set_position(f.x - b.x + w.decalage[0], f.y - b.y + w.decalage[1]);
            w.visible = !this.fen.is_fullscreen();
        }
        this.peau.regle({
            taille: [b.width, b.height], cadre: [f.x - b.x, f.y - b.y, f.width, f.height], trait: [reglages.settings.get_int('coins') * S, 1, 0, 0],
            haut: [0, 0, 0, -1], bas: [0, 0, 0, -1],  // -1 : on garde l'ombre autour du cadre
        });
    }

    detruit() {
        this.fen.disconnectObject(this);
        this.surface.remove_effect(this.peau);
        for (const w of this.feux)
            w.destroy();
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
        this.attentes = new Map();
        this.refus = new Map();
        dock.lance = (app, depuis) => this.lance(app, depuis);
        this._lisTailles();
        Shell.AppSystem.get_default().connectObject('installed-changed', () => this._oublie(), this);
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
            const attendue = pile.includes('_mapWindow@') && this._attendue(acteur.meta_window);
            if (acteur.meta_window.window_type !== Meta.WindowType.NORMAL && !attendue)
                return true;
            if (pile.includes('_sizeChangeWindow@'))
                return !this.vols.has(acteur);
            if (fige() || !this.dock.present || !attendue && !this._icone(acteur.meta_window))
                return true;
            this.prets.add(acteur);
            return false;
        };

        global.display.connectObject('notify::focus-window', () => {
            const f = global.display.focus_window, E = Clutter.EventType;
            if (!f || !this.attentes.size || this.vols.has(f.get_compositor_private()) || this._attendue(f))
                return;
            // Un clic ou le clavier : on veut passer à autre chose. Sans l'un ni l'autre, c'est GNOME qui redonne la main
            // à la fenêtre d'avant, ou Android qui démarre : on continue d'attendre.
            const e = Clutter.get_current_event()?.type() ?? E.MOTION;
            if (![E.MOTION, E.ENTER, E.LEAVE].includes(e) || f !== this.quittee && ![...this.attentes.keys()].some(id => id.startsWith('waydroid.')))
                this.renonce();
            else
                GLib.idle_add(GLib.PRIORITY_DEFAULT, () => {
                    if (this.attentes.size)
                        global.display.unset_input_focus(global.get_current_time());
                    return GLib.SOURCE_REMOVE;
                });
        }, this);

        this.coins = new Map();
        for (const a of global.get_window_actors())
            this._arrondit(a);
        const gwm = this.gwm = global.window_manager;
        this.ids = [
            gwm.connect('map', (_g, a) => {
                this._arrondit(a);
                a.meta_window.connectObject('unmanaging', f => this._retient(f, 'ferme'), a);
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

    // Clic sur une appli fermée : le mouvement part tout de suite, l'appli se charge pendant ce temps.
    lance(app, depuis = null) {
        const id = app.get_id(), d = this.dock, deja = this.attentes.get(id);
        this.refus.delete(id);
        if (deja) {
            if (!deja.monte)
                deja.sort(false);
            return;
        }
        if (fige() || !d.present) {
            app.activate();
            d.par.get(id)?.attend();
            return;
        }
        d.lances.add(app);
        d.range();
        const v = new Vol(this, null, d.icone(app), {app, ...this._prevoit(id)});
        this.attentes.set(id, v);
        v.sort(true, depuis);
        v.delai = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, patience(id) * St.Settings.get().slow_down_factor, () => {
            v.delai = 0;
            this.renonce(v);
            return GLib.SOURCE_REMOVE;
        });
        // Plus aucune fenêtre n'a la main : cliquer sur une autre, c'est vouloir y retourner.
        this.quittee = global.display.focus_window ?? this.quittee;
        global.display.unset_input_focus(global.get_current_time());
        app.activate();
        d.maj();
    }

    // L'appli tarde trop, ou on est passé à autre chose : la fenêtre d'attente rentre dans l'icône.
    renonce(v = null) {
        for (const x of v ? [v] : [...this.attentes.values()]) {
            if (x.monte)
                x.rentre();
        }
    }

    // Bouton rouge pendant le chargement : l'appli ne doit pas s'ouvrir quand même.
    annule(v) {
        this.refus.set(v.app.get_id(), GLib.get_monotonic_time() + patience(v.app.get_id()) * 1000000);
        this.renonce(v);
    }

    // La fenêtre qu'on attendait, ou rien.
    _attendue(f) {
        const {NORMAL, DIALOG, MODAL_DIALOG} = Meta.WindowType;
        if (!f || !this.attentes.size || f.get_wm_class() === 'Waydroid' || f.get_transient_for() || ![NORMAL, DIALOG, MODAL_DIALOG].includes(f.window_type) || f.get_frame_rect().width < 40)
            return null;
        const app = Shell.WindowTracker.get_default().get_window_app(f), v = this.attentes.get(app?.get_id());
        return v ?? (this.attentes.size === 1 && (!app || app.is_window_backed()) ? [...this.attentes.values()][0] : null);
    }

    // La taille d'une fenêtre avant qu'elle existe : celle de la dernière fois. Certaines applis reprennent leur dernière
    // taille, d'autres reviennent toujours à la même : on note les deux et on voit laquelle elles suivent.
    _prevoit(id) {
        const m = Main.layoutManager, z = m.getWorkAreaForMonitor(m.primaryIndex), S = this.dock.S, t = this.tailles[id] ?? {};
        if (id.startsWith('waydroid.')) {  // Android ouvre toutes ses applis au même endroit, en forme de téléphone
            const w = Math.round(z.height * .444), h = Math.round(z.height * .788);
            return {B: {x: z.x + Math.floor((z.width - w) / 2), y: z.y + Math.round(z.height * .091), w, h}, plein: false};
        }
        const [l, h, plein] = t.reprend !== false && t.ferme || t.ouvre || [1000, 650, false];
        if (plein)
            return {B: {x: z.x, y: z.y, w: z.width, h: z.height}, plein: true};
        const B = {w: Math.min(z.width, Math.round(l * S)), h: Math.min(z.height, Math.round(h * S))};
        B.x = z.x + Math.floor((z.width - B.w) / 2);
        B.y = this._auDessus(z.y + Math.floor((z.height - B.h) / 2), B.h);
        return {B, plein: false};
    }

    _retient(f, quand) {
        const app = f?.window_type === Meta.WindowType.NORMAL && !f.get_transient_for() && !f.minimized && Shell.WindowTracker.get_default().get_window_app(f);
        const {width, height} = f?.get_frame_rect() ?? {}, S = this.dock.S;
        if (!this.tailles || !app || app.is_window_backed() || !(width > 40))
            return;
        const t = this.tailles[app.get_id()] ??= {}, n = [Math.round(width / S), Math.round(height / S), !!pleine(f)];
        const pareil = o => o && n.every((v, i) => v === o[i]);
        if (quand === 'ouvre' && t.ferme && pareil(t.ferme) !== pareil(t.ouvre))
            t.reprend = pareil(t.ferme);
        if (pareil(t[quand]))
            return;
        t[quand] = n;
        this._garde();
    }

    // Une appli désinstallée : on enlève ses notifications et on oublie la taille de sa fenêtre.
    _oublie() {
        const s = Shell.AppSystem.get_default();
        for (const n of Main.messageTray.getSources()) {
            if (n.policy.id !== 'generic' && !s.lookup_app(`${n.policy.id}.desktop`))
                n.destroy();
        }
        const parties = Object.keys(this.tailles).filter(id => !this.livrees.includes(id) && !s.lookup_app(id));
        for (const id of parties)
            delete this.tailles[id];
        if (parties.length)
            this._garde();
    }

    _garde() {
        this._ecrit ||= GLib.timeout_add_seconds(GLib.PRIORITY_LOW, 3, () => {
            this._ecrit = 0;
            GLib.mkdir_with_parents(GLib.path_get_dirname(this.fichier), 0o700);
            Gio.File.new_for_path(this.fichier).replace_contents_bytes_async(
                new GLib.Bytes(new TextEncoder().encode(JSON.stringify(this.tailles))), null, false, Gio.FileCreateFlags.NONE, null, null);
            return GLib.SOURCE_REMOVE;
        });
    }

    _lisTailles() {
        this.fichier = GLib.build_filenamev([GLib.get_user_cache_dir(), 'teraoctet', 'fenetres.json']);
        this.tailles = {};
        for (const f of [`${PARTAGE}/fenetres.json`, this.fichier]) {
            try {
                Object.assign(this.tailles, JSON.parse(new TextDecoder().decode(GLib.file_get_contents(f)[1])));
            } catch {
                // Pas encore de fichier.
            }
            this.livrees ??= Object.keys(this.tailles);
            // Nos applis se règlent sur la hauteur de l'écran.
            for (const [id, t] of Object.entries(this.tailles)) {
                if (f !== this.fichier && id.startsWith('org.teraoctet.'))
                    t.ouvre = t.ouvre.map(v => typeof v === 'number' ? Math.round(v * this.dock.K) : v);
            }
        }
    }

    _arrondit(a) {
        const f = a.meta_window, T = Meta.WindowType;
        // Les applis du système et celles de GNOME ont déjà les bons coins. Toutes les autres les reçoivent ici.
        const deja = f.get_client_type() !== Meta.WindowClientType.X11 && (!f.get_sandboxed_app_id() || f.gtk_application_id);
        if (deja || ![T.NORMAL, T.DIALOG, T.MODAL_DIALOG].includes(f.window_type) || !a.get_first_child() || this.coins.has(a))
            return;
        this.coins.set(a, new Coins(a));
        a.connectObject('destroy', () => this.coins.delete(a), this);
    }

    _icone(fen) {
        if (cachee(fen))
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
        const f = acteur.meta_window, attente = neuve && this._attendue(f), pret = this.prets.delete(acteur);
        if (neuve) {
            const id = Shell.WindowTracker.get_default().get_window_app(f)?.get_id(), limite = this.refus.get(id);
            if (limite && f.window_type === Meta.WindowType.NORMAL) {
                this.refus.delete(id);
                if (GLib.get_monotonic_time() < limite) {
                    // Si elle refuse de se fermer, elle réapparaît.
                    acteur.opacity = 0;
                    acteur.ease({opacity: 255, delay: 1500, duration: 150});
                    f.delete(global.get_current_time());
                    return;
                }
            }
        }
        if (!pret) {
            if (attente)
                this.renonce(attente);
            return;
        }
        if (neuve)
            this._degage(f);
        if (neuve && android(f)) {
            if (attente) {
                this._arrivee(attente);
                attente.cede();
            }
            return;
        }
        if (attente) {
            this._arrivee(attente);
            this.vols.set(acteur, attente);
            attente.adopte(acteur);
            return;
        }
        const deja = this.vols.get(acteur);
        if (deja) {
            deja.sort(false);
            return;
        }
        const v = this._vol(acteur, this._icone(f));
        v.neuve = neuve;
        v.sort(true);
    }

    // Une fenêtre neuve ne passe pas sous le dock si elle tient au-dessus.
    _degage(f) {
        if (pleine(f) || f.get_monitor() !== Main.layoutManager.primaryIndex)
            return;
        const r = f.get_frame_rect(), y = r.height ? this._auDessus(r.y, r.height) : r.y;
        if (y !== r.y)
            f.move_frame(false, r.x, y);
    }

    _auDessus(y, h) {
        const S = this.dock.S, haut = Main.layoutManager.primaryMonitor.y + (BARRE + 8) * S, bas = this.dock.haut - 10 * S;
        return y + h > bas && h <= bas - haut ? Math.round(bas - h) : y;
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

    // L'appli n'est plus attendue : sa fenêtre est là, ou on a renoncé.
    _arrivee(vol) {
        if (vol.delai)
            GLib.source_remove(vol.delai);
        vol.delai = 0;
        this.attentes.delete(vol.app.get_id());
        this.dock.lances.delete(vol.app);
        this.dock.bientot(true);
    }

    oublie(vol) {
        if (vol.acteur) {
            this.vols.delete(vol.acteur);
            if (vol.mort && vol.monte && vol.neuve)
                this._retient(vol.fen, 'ouvre');
        }
        if (this.attentes.get(vol.app?.get_id()) === vol)
            this._arrivee(vol);
    }

    detruit() {
        global.display.disconnectObject(this);
        Shell.AppSystem.get_default().disconnectObject(this);
        for (const v of [...this.vols.values(), ...this.attentes.values()])
            v.finit();
        if (this._ecrit)
            GLib.source_remove(this._ecrit);
        this._ecrit = 0;
        this.tailles = null;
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
