// Le dock : la seule chose transparente de Teraoctet.
import Clutter from 'gi://Clutter';
import Cogl from 'gi://Cogl';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {getPointerWatcher} from 'resource:///org/gnome/shell/ui/pointerWatcher.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';

import {Anim, borne, fige, reglages, vie} from './ressorts.js';
import {LEGER, T, android, cachee, cadre, connue, gicon, image, menuAppli} from './outils.js';

const IC = 54, ECART = 11, HAUT = 11, COTE = 13, BAS = 17, MARGE = 12, SEP = 5.5, FUITE = 116;
const FORMES = {'Teraoctet-ronde': 2.6, 'Teraoctet-carree': 5};
const TAILLES = {petit: .85, moyen: 1, grand: 1.2};
// Flou en pixels, puis part de blanc.
const VERRES = {cristal: [3, .11], verre: [14, .2], givre: [30, .45]};

const Verre = GObject.registerClass(
class TeraoctetVerre extends Shell.GLSLEffect {
    _init() {
        super._init();
        this._ou = {};
        for (const n of ['taille', 'forme', 'teinte', 'bord'])
            this._ou[n] = this.get_uniform_location(n);
    }

    vfunc_build_pipeline() {
        this.add_glsl_snippet(Cogl.SnippetHook.FRAGMENT, `
uniform vec2 taille;
uniform vec2 forme;
uniform vec4 teinte;
uniform vec4 bord;
float loin(vec2 p) {
  vec2 q = abs(p - taille * 0.5) - taille * 0.5 + forme.x;
  return length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - forme.x;
}
`, `
vec2 p = cogl_tex_coord_in[0].xy * (taille + 3.0) - 2.0;
vec3 c = cogl_color_out.a > 0.0 ? cogl_color_out.rgb / cogl_color_out.a : vec3(0.0);
c = clamp(mix(vec3(dot(c, vec3(0.213, 0.715, 0.072))), c, 1.35), 0.0, 1.0);
c = mix(c, teinte.rgb, teinte.a);
float d = loin(p);
c = mix(c, vec3(1.0), bord.x * clamp(d / forme.y + 1.5, 0.0, 1.0));
c = mix(c, vec3(1.0), bord.y * clamp(loin(p - vec2(0.0, 1.5 * forme.y)) + 0.5, 0.0, 1.0));
c = mix(c, vec3(1.0), bord.z * clamp(loin(p + vec2(0.0, forme.y)) + 0.5, 0.0, 1.0));
cogl_color_out = vec4(c, 1.0) * cogl_color_in.a * clamp(0.5 - d, 0.0, 1.0);
`, false);
    }

    regle(valeurs) {
        for (const n in valeurs)
            this.set_uniform_float(this._ou[n], valeurs[n].length, valeurs[n]);
        this.queue_repaint();
    }
});

class Icone {
    constructor(dock, {app = null, nom = null, icone = null, action = null, menu = null}) {
        this.dock = dock;
        this.app = app;
        this.action = action;
        this.vues = new Set();
        this.nom = nom ?? app.get_name();
        this.source = icone ?? app.get_icon();
        this.bouton = new St.Button({
            style_class: 'teraoctet-icone', track_hover: true, can_focus: true, accessible_name: this.nom,
            button_mask: St.ButtonMask.ONE | St.ButtonMask.TWO, scale_x: 0, scale_y: 0,
        });
        this.bouton.set_pivot_point(.5, .5);
        this.point = new St.Widget({style_class: 'teraoctet-point', scale_x: 0, scale_y: 0});
        this.point.set_pivot_point(.5, .5);
        this.an = new Anim({y: 0, sc: 1}, s => {
            this._pose();
            this.guet?.(s.y.v);
        });
        this.guet = null;
        this.ge = new Anim({ho: 0, pr: 1}, () => this._pose());
        this.place = new Anim({x: 0, en: 0, pt: 0}, s => {
            this.bouton.translation_x = s.x.v;
            this.bouton.scale_x = this.bouton.scale_y = Math.max(0, s.en.v);
            this.point.translation_x = s.x.v + (this.taille - this.point.width) / 2;
            this.point.scale_x = this.point.scale_y = Math.max(0, s.pt.v);
        });
        this.bouton.connectObject(
            'clicked', (_b, n) => dock.clic(this, n),
            'notify::hover', () => this._survol(),
            'notify::pressed', () => this.ge.va({pr: this.bouton.pressed ? .86 : 1}, this.bouton.pressed ? [.14, 1] : vie().ui),
            'button-press-event', (_b, e) => this._presse(e),
            'motion-event', (_b, e) => this._bouge(e),
            'button-release-event', () => this._lache(),
            'popup-menu', () => this.menu_(),
            'touch-event', (_b, e) => this._touche(e), this);
        this._menu = menu;
        this.dessine();
    }

    dessine() {
        this.image?.destroy();
        const d = this.dock;
        this.taille = Math.round(IC * d.u);
        this.image = image(this.source, this.taille / d.S);
        this.image.set_pivot_point(.5, .5);
        this.image.opacity = this.vues.size ? 0 : 255;
        this.bouton.set_size(this.taille, this.taille);
        this.bouton.set_child(this.image);
        this.bouton.set_position(0, HAUT * d.u);
        this.point.set_position(0, (HAUT + IC + 5) * d.u);
        const c = connue(this.source);
        this.couleurs = c ?? {haut: [1, 1, 1], bas: [.93, .945, .973]};
        this.part = c ? 1 : .66;
        this._dessin = c?.dessin ?? this.source;
    }

    // Le dessin seul, sans son fond : c'est lui qui s'efface quand l'icône devient une fenêtre.
    motif() {
        return new St.Icon({gicon: this._dessin, icon_size: 128, fallback_icon_name: 'application-x-executable'});
    }

    _pose() {
        if (this.suivie)
            return;
        const {y, sc} = this.an.s, {ho, pr} = this.ge.s;
        this.image.translation_y = y.v - 4 * this.dock.S * ho.v;
        this.image.scale_x = this.image.scale_y = Math.max(0, sc.v * pr.v);
    }

    _survol() {
        const h = this.bouton.hover;
        this.ge.va({ho: h ? 1 : 0}, vie().ui);
        this.dock.etiquette(h ? this : null, this);
    }

    // Où l'icône se pose, dock sorti.
    rect() {
        const d = this.dock, t = this.taille;
        return {x: d.ecran.x + d.anL.s.x.to + this.place.s.x.to, y: d.haut + HAUT * d.u, w: t, h: t};
    }

    // Où elle se repose, un peu soulevée quand la souris est dessus.
    repos() {
        const r = this.rect();
        r.y -= 4 * this.dock.S * this.ge.s.ho.v;
        return r;
    }

    // Une fenêtre en sort ou s'y pose : l'icône et elle ne font plus qu'un, donc aucun saut quand l'une remplace l'autre.
    suit(vol, cx, cy, z) {
        if (this.suivie !== vol) {
            this.suivie = vol;
            this.image.remove_all_transitions();
            this.an.pose({y: 0, sc: 1});
            this.image.opacity = 255;
        }
        const d = this.dock, t = this.taille / 2;
        this.image.translation_x = cx - (d.ecran.x + d.anL.s.x.v + this.place.s.x.v + t);
        this.image.translation_y = cy - (d.haut + d.corps.translation_y + HAUT * d.u + t);
        this.image.scale_x = this.image.scale_y = Math.max(0, z);
    }

    lache(vol) {
        if (this.suivie !== vol)
            return;
        this.suivie = null;
        this.image.translation_x = 0;
        this.image.opacity = this.vues.size ? 0 : 255;
        this._pose();
    }

    // Où on la voit en ce moment.
    rectVu() {
        const [x, y] = this.image.get_transformed_position(), [w, h] = this.image.get_transformed_size();
        return w > 1 && Number.isFinite(x) ? {x, y, w, h} : this.rect();
    }

    // Une fenêtre occupe la place : l'icône n'est plus dans le dock.
    absente(vol, oui, net = false) {
        if (oui)
            this.vues.add(vol);
        else
            this.vues.delete(vol);
        const cachee = this.vues.size > 0;
        this.image.remove_all_transitions();
        if (net || fige()) {
            this.image.opacity = cachee ? 0 : 255;
            return;
        }
        this.image.ease({opacity: cachee ? 0 : 255, duration: 130, mode: Clutter.AnimationMode.EASE_OUT_QUAD});
        this.an.s.sc.v = cachee ? 1 : .5;
        this.an.va({sc: cachee ? .5 : 1}, [.2, 1]);
        if (cachee)
            this.an.fin = () => this.an.pose({sc: 1});
    }

    // Elle bat doucement tant que l'appli se prépare.
    attend() {
        if (this._battre || fige())
            return;
        let n = 0;
        this._battre = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 380, () => {
            if (++n > 26 || !this.app || this.app.get_n_windows()) {
                this._battre = 0;
                if (!this.guet && !this.an.s.y.to)
                    this.an.va({sc: 1}, vie().ui);
                return GLib.SOURCE_REMOVE;
            }
            this.an.va({sc: n % 2 ? .86 : 1}, [.5, 1]);
            return GLib.SOURCE_CONTINUE;
        });
    }

    _presse(e) {
        if (e.get_button() === 3) {
            this.menu_();
            return Clutter.EVENT_STOP;
        }
        this._depart = e.get_button() === 1 && this.app ? e.get_coords()[0] : null;
        return Clutter.EVENT_PROPAGATE;
    }

    _touche(e) {
        if (e.type() === Clutter.EventType.TOUCH_BEGIN) {
            this._long = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 550, () => {
                this._long = 0;
                this.bouton.fake_release();
                this.menu_();
                return GLib.SOURCE_REMOVE;
            });
        } else if (this._long && e.type() !== Clutter.EventType.TOUCH_UPDATE) {
            GLib.source_remove(this._long);
            this._long = 0;
        }
        return Clutter.EVENT_PROPAGATE;
    }

    _bouge(e) {
        if (this._depart == null)
            return Clutter.EVENT_PROPAGATE;
        const [x] = e.get_coords();
        if (!this._tire) {
            if (Math.abs(x - this._depart) < 9 * this.dock.S)
                return Clutter.EVENT_PROPAGATE;
            this.bouton.fake_release();
            this._tire = {grab: global.stage.grab(this.bouton), ecart: this.place.s.x.v - x + this.dock.x};
            this.dock.etiquette(null, this);
            this.dock.icones_.set_child_above_sibling(this.bouton, null);
        }
        this.dock.glisse(this, x + this._tire.ecart - this.dock.x);
        return Clutter.EVENT_STOP;
    }

    _lache() {
        this._depart = null;
        if (!this._tire)
            return Clutter.EVENT_PROPAGATE;
        this._tire.grab.dismiss();
        this._tire = null;
        this.dock.pose(this);
        return Clutter.EVENT_STOP;
    }

    get tiree() {
        return !!this._tire;
    }

    menu_() {
        if (!this.menu) {
            if (this.app) {
                this.menu = menuAppli(this.bouton, St.Side.BOTTOM, this.app);
            } else if (this._menu) {
                this.menu = new PopupMenu.PopupMenu(this.bouton, .5, St.Side.BOTTOM);
                for (const [t, f] of this._menu)
                    this.menu.addAction(t, f);
                this.menu.actor.add_style_class_name('teraoctet-menu');
                this.menu.actor.hide();
                Main.uiGroup.add_child(this.menu.actor);
            } else {
                return;
            }
            this.dock.menus.addMenu(this.menu);
            this.menu.connect('open-state-changed', () => this.dock.pauses?.maj());
        }
        this.dock.etiquette(null, this);
        this.menu.open();
    }

    detruit() {
        if (this._battre)
            GLib.source_remove(this._battre);
        if (this._long)
            GLib.source_remove(this._long);
        this._tire?.grab.dismiss();
        for (const a of [this.an, this.ge, this.place])
            a.arrete();
        this.menu?.destroy();
        this.bouton.destroy();
        this.point.destroy();
    }
}

export class Dock {
    constructor({tiroir}) {
        this.par = new Map();
        this.lances = new Set();
        this.retours = new Map();
        this.ordre = [];
        this.panneau = false;
        this.montre = false;
        this.plein = false;
        this.y = 0;
        this.x = this.l = 0;
        this.S = this.u = this.K = 1;
        this.contexte = St.ThemeContext.get_for_stage(global.stage);

        // Une bande sans vie propre ; seuls le verre et les icônes prennent la souris.
        this.acteur = new St.Widget({name: 'teraoctetDock'});
        this.corps = new St.Widget();
        this.acteur.add_child(this.corps);
        this.ombre = new St.Widget({style_class: 'teraoctet-dock-ombre'});
        this.corps.add_child(this.ombre);
        this._verre();
        this.icones_ = new Clutter.Actor();
        this.pastille = new St.Widget({style_class: 'teraoctet-pastille', opacity: 0});
        this.trait = new St.Widget({style_class: 'teraoctet-sep'});
        for (const a of [this.pastille, this.trait, this.icones_])
            this.corps.add_child(a);
        this.bulle = new St.Label({style_class: 'teraoctet-bulle', opacity: 0, visible: false});

        Main.layoutManager.addChrome(this.acteur, {affectsInputRegion: false, affectsStruts: false, trackFullscreen: false});
        Main.layoutManager.trackChrome(this.verre, {affectsInputRegion: true, trackFullscreen: false});
        // Fine bande au bas de l'écran : la souris y rappelle le dock.
        this.seuil = new St.Widget({reactive: true, visible: false});
        Main.layoutManager.addChrome(this.seuil, {affectsInputRegion: true, affectsStruts: false, trackFullscreen: true});
        Main.uiGroup.add_child(this.bulle);
        this.menus = new PopupMenu.PopupMenuManager(this.acteur);

        this.anL = new Anim({x: 0, l: 0}, s => {
            this.x = this.ecran.x + s.x.v;
            this.verre.set_size(Math.max(1, Math.round(s.l.v)), this.h);
            this.verre.translation_x = this.ombre.translation_x = this.icones_.translation_x = s.x.v;
            this.ombre.set_size(Math.round(s.l.v), this.h);
            this._trait();
            this._reflet();
        });
        this.anY = new Anim({y: 0}, s => {
            this.corps.translation_y = s.y.v;
            this.corps.visible = !this.bloque && s.y.v < (FUITE - 1) * this.S;
            this._reflet();
        });
        this.anP = new Anim({x: 0, op: 0}, s => this._pastille(s));

        this.applis = new Icone(this, {nom: T('Toutes les applis', 'All apps'), icone: gicon('teraoctet-applis'), action: () => tiroir()});
        this.corbeille = new Icone(this, {
            nom: T('Corbeille', 'Trash'), icone: gicon('user-trash'), action: () => this._ouvre('trash:///'),
            menu: [[T('Ouvrir', 'Open'), () => this._ouvre('trash:///')], [T('Vider la corbeille', 'Empty Trash'), () => this._vide()]],
        });
        for (const i of [this.applis, this.corbeille])
            this._pose(i);

        const s = Shell.AppSystem.get_default(), d = global.display, g = global.window_manager, w = global.workspace_manager;
        const maj = () => this.bientot(), range = () => this.bientot(true);
        for (const [o, l, f] of [
            [AppFavorites.getAppFavorites(), ['changed'], range],
            [s, ['app-state-changed', 'installed-changed'], range],
            [d, ['notify::focus-window', 'restacked', 'in-fullscreen-changed', 'window-left-monitor', 'grab-op-end'], maj],
            [g, ['size-changed', 'minimize', 'unminimize', 'map', 'destroy'], maj],
            [w, ['active-workspace-changed'], maj],
            [Main.layoutManager, ['monitors-changed'], () => this.mesure()],
            [this.contexte, ['notify::scale-factor'], () => this.mesure()],
            [Main.sessionMode, ['updated'], maj],
            [reglages.settings, ['changed::verre', 'changed::temoin'], () => this._aspect()],
            [reglages.settings, ['changed::dock'], () => this.mesure()],
            [St.Settings.get(), ['notify::gtk-icon-theme'], () => this._redessine()],
        ])
            o.connectObject(...l.flatMap(n => [n, f]), this);
        this.seuil.connect('enter-event', () => this._rappelle());
        this.seuil.connect('touch-event', () => {
            this._rappelle();
            this._dehors = GLib.get_monotonic_time() + 3000000;
        });
        this._aspect();
        this.mesure();
    }

    get present() {
        return !this.bloque && Main.sessionMode.currentMode === 'user';
    }

    get forme() {
        return FORMES[St.Settings.get().gtk_icon_theme] ?? 3.3;
    }

    // Le verre : une copie du bureau derrière le dock, floutée puis découpée.
    _verre() {
        this.verre = new St.Widget({style_class: 'teraoctet-verre', reactive: true, clip_to_allocation: true});
        this.corps.add_child(this.verre);
        if (LEGER) {
            this.verre.add_style_class_name('leger');
            return;
        }
        this.effet = new Verre();
        this.verre.add_effect(this.effet);
        this.flou = new Shell.BlurEffect({mode: Shell.BlurMode.ACTOR, brightness: 1});
        this.fondFlou = new Clutter.Actor({clip_to_allocation: true});
        this.copie = new Clutter.Clone({source: global.window_group});
        this.fondFlou.add_child(this.copie);
        this.fondFlou.add_effect(this.flou);
        this.verre.add_child(this.fondFlou);
    }

    // Autour du dock, le flou prend un peu de décor en plus pour que ses bords ne tirent pas.
    _reflet() {
        if (LEGER || !this.h)
            return;
        const m = 40 * this.S, l = this.verre.width, y = this.haut + this.corps.translation_y;
        this.fondFlou.set_position(-m, -m);
        this.fondFlou.set_size(l + 2 * m, this.h + 2 * m);
        this.copie.set_translation(m - this.x, m - y, 0);
        const [b, v] = VERRES[reglages.settings.get_string('verre')] ?? VERRES.cristal;
        this.flou.radius = 2 * this.S * (this.sur ? Math.max(9, b) : b);
        this.effet.regle({
            taille: [l, this.h], forme: [30 * this.u, this.S],
            teinte: this.sur ? [.357, .435, .612, .2] : [1, 1, 1, v], bord: this.sur ? [.7, 0, 0, 0] : [.28, .5, .2, 0],
        });
    }

    _aspect() {
        this.temoin = reglages.settings.get_string('temoin');
        for (const t of ['barre', 'point', 'socle'])
            this.acteur[t === this.temoin ? 'add_style_class_name' : 'remove_style_class_name'](t);
        this._rayons();
        this.anP.dessin(this.anP.s);
        this._reflet();
        this.bientot();
    }

    // Les arrondis suivent la taille du dock.
    _rayons() {
        const r = n => `border-radius: ${Math.round(n * this.u / this.S)}px;`;
        this.ombre.style = this.verre.style = r(30);
        this.pastille.style = r(this.temoin === 'socle' ? 23 : 3);
    }

    _redessine() {
        for (const i of this._tous())
            i.dessine();
    }

    _tous() {
        return [...this.par.values(), this.applis, this.corbeille];
    }

    mesure() {
        this.ecran = Main.layoutManager.primaryMonitor;
        if (!this.ecran)
            return;
        this.S = this.contexte.scale_factor;
        // 1 à partir de 1080 points de haut, moins sur un petit écran. Même calcul que K dans commun.py.
        this.K = borne(this.ecran.height / this.S / 1080, .86, 1);
        // Ce calque n'a pas de taille dans GNOME : sans elle, sa copie sous le verre serait vide.
        global.window_group.set_size(global.screen_width, global.screen_height);
        this.u = 0;
        this.range();
        this.maj();
    }

    // Que des applis épinglées, ouvertes ou en train de s'ouvrir, dans un ordre stable.
    _liste() {
        const f = AppFavorites.getAppFavorites().getFavorites();
        const o = Shell.AppSystem.get_default().get_running().filter(a => !f.includes(a) && (this.lances.has(a) || a.get_windows().some(w => !cachee(w))));
        o.push(...[...this.lances].filter(a => !f.includes(a) && !o.includes(a)));
        const rang = a => {
            const i = this.ordre.indexOf(a);
            return i < 0 ? 999 : i;
        };
        return [...f, ...o.sort((a, b) => rang(a) - rang(b))];
    }

    // L'icône d'une appli, créée tout de suite si elle n'est pas encore dans le dock.
    icone(app) {
        if (!this.par.has(app.get_id()))
            this.range();
        return this.par.get(app.get_id()) ?? this.applis;
    }

    _pose(i) {
        this.icones_.add_child(i.point);
        this.icones_.add_child(i.bouton);
        this.verre && Main.layoutManager.trackChrome(i.bouton, {affectsInputRegion: true, affectsStruts: false, trackFullscreen: false});
    }

    range() {
        const e = this.ecran, liste = this._liste(), n = liste.length + 2;
        if (!e)
            return;
        const long = 2 * COTE + n * IC + SEP + ECART * n;
        // Le dock rétrécit plus vite que l'écran : autour de 7 % de sa hauteur partout.
        const voulue = borne(1 - 1.5 * (1 - e.height / this.S / 1080), .72, 1) * (TAILLES[reglages.settings.get_string('dock')] ?? 1);
        const u = this.S * Math.min(voulue, (e.width - 24 * this.S) / (long * this.S));
        const neuf = u !== this.u;
        this.u = u;
        this.h = Math.round((HAUT + IC + BAS) * u);
        this.haut = e.y + e.height - this.h - MARGE * this.S;
        if (neuf) {
            this.acteur.set_position(e.x, this.haut);
            this.acteur.set_size(e.width, this.h + MARGE * this.S);
            this.seuil.set_position(e.x, e.y + e.height - 2);
            this.seuil.set_size(e.width, 2);
            this.trait.set_position(0, (HAUT + 6) * u);
            this.trait.set_size(Math.max(1, Math.round(1.5 * u)), (IC - 12) * u);
            this._rayons();
            this._redessine();
        }
        this.ordre = liste;
        const voulu = new Set(liste.map(a => a.get_id()));
        for (const [id, i] of [...this.par]) {
            if (voulu.has(id) || i.vues.size || i.suivie)
                continue;
            this.par.delete(id);
            i.bouton.reactive = false;
            this.etiquette(null, i);
            i.place.va({en: 0, pt: 0}, [.26, 1], () => i.detruit());
        }
        const premier = !this.l, L = long * u;
        this.l = L;
        const x0 = (e.width - L) / 2;
        let x = COTE * u;
        const pose = i => {
            const nouvelle = i.place.s.en.to === 0;
            if (nouvelle || premier || neuf)
                i.place.s.x.v = x;
            if (!i.tiree)
                i.place.va({x, en: 1}, vie().ui);
            else
                i.place.s.x.to = x;
            i.but = x;
            if (premier)
                i.place.pose({x, en: 1});
            x += (IC + ECART) * u;
        };
        for (const a of liste) {
            const id = a.get_id();
            if (!this.par.has(id)) {
                const i = new Icone(this, {app: a});
                this.par.set(id, i);
                this._pose(i);
            }
            // Appli sans raccourci : GNOME en refait une autre, au même nom, dès que sa fenêtre change d'identité.
            this.par.get(id).app = a;
            pose(this.par.get(id));
        }
        this.xSep = x + 2 * u;
        x += (SEP + ECART) * u;
        pose(this.applis);
        pose(this.corbeille);
        this.anL.s.l.to = L;
        if (premier || neuf)
            this.anL.pose({x: x0, l: L});
        else
            this.anL.va({x: x0, l: L}, vie().ui);
    }

    _trait() {
        const d = this.anL.s.l.to - this.anL.s.l.v;
        this.trait.translation_x = this.anL.s.x.v + (this.xSep ?? 0) - d;
    }

    // On déplace une icône à la souris : les autres lui font de la place.
    glisse(i, x) {
        const n = this.ordre.length, pas = (IC + ECART) * this.u, m = COTE * this.u;
        i.place.pose({x: borne(x, m / 2, m + (n - 1) * pas + m / 2)});
        const k = borne(Math.round((i.place.s.x.v - m) / pas), 0, n - 1), a = this.ordre.indexOf(i.app);
        if (a < 0 || a === k)
            return;
        this.ordre.splice(a, 1);
        this.ordre.splice(k, 0, i.app);
        this.ordre.forEach((app, j) => {
            const o = this.par.get(app.get_id());
            if (o && o !== i)
                o.place.va({x: m + j * pas}, vie().ui);
        });
    }

    pose(i) {
        const f = AppFavorites.getAppFavorites(), id = i.app.get_id();
        const rang = this.ordre.slice(0, this.ordre.indexOf(i.app)).filter(a => f.isFavorite(a.get_id())).length;
        if (f.isFavorite(id))
            f.moveFavoriteToPos(id, rang);
        else if (rang < f.getFavorites().length)
            f.addFavoriteAtPos(id, rang);
        this.range();
        this.maj();
    }

    clic(i, bouton) {
        this.etiquette(null, i);
        if (i.action) {
            i.action();
            return;
        }
        const {app} = i, w = global.workspace_manager.get_active_workspace();
        const fs = app.get_windows().filter(f => !cachee(f) && f.located_on_workspace(w));
        const [, , mods] = global.get_pointer();
        if (bouton === 2 || mods & Clutter.ModifierType.CONTROL_MASK && fs.length) {
            app.open_new_window(-1);
            i.attend();
            return;
        }
        if (!fs.length) {
            if (app.get_n_windows())
                app.activate();
            else
                this.lance(app);
            return;
        }
        let f = global.display.focus_window;
        while (f?.get_transient_for())
            f = f.get_transient_for();
        if (f && fs.includes(f) && !f.minimized && f.can_minimize())
            f.minimize();
        else
            Main.activateWindow(fs[0]);
    }

    // L'icône sous la souris : un clic hors d'un panneau ouvert compte aussi pour le dock.
    sous(x, y) {
        return this._tous().find(o => {
            const r = o.rect();
            return x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        });
    }

    _ouvre(uri) {
        Gio.AppInfo.launch_default_for_uri_async(uri, global.create_app_launch_context(0, -1), null, null);
    }

    _vide() {
        Gio.DBus.session.call('org.gnome.Nautilus', '/org/gnome/Nautilus/FileOperations2', 'org.gnome.Nautilus.FileOperations2', 'EmptyTrash',
            new GLib.Variant('(ba{sv})', [true, {}]), null, Gio.DBusCallFlags.NONE, -1, null, null);
    }

    etiquette(i, source) {
        if (!i && this._bulleDe !== source)
            return;
        this._bulleDe = i;
        const b = this.bulle;
        b.remove_all_transitions();
        if (!i) {
            b.ease({opacity: 0, duration: 120, onComplete: () => b.hide()});
            return;
        }
        b.text = i.nom;
        b.show();
        Main.uiGroup.set_child_above_sibling(b, null);
        const r = i.rect(), [, l] = b.get_preferred_width(-1);
        b.set_position(Math.round(borne(r.x + r.w / 2 - l / 2, this.ecran.x + 6, this.ecran.x + this.ecran.width - l - 6)), Math.round(r.y - 54 * this.S));
        b.ease({opacity: 255, duration: 120});
    }

    // Regroupe les changements : une seule mise à jour par image.
    bientot(range = false) {
        this._range ||= range;
        if (this._tard)
            return;
        this._tard = global.compositor.get_laters().add(Meta.LaterType.BEFORE_REDRAW, () => {
            this._tard = 0;
            if (this._range)
                this.range();
            this._range = false;
            this.maj();
            return GLib.SOURCE_REMOVE;
        });
    }

    _fenetres() {
        const m = Main.layoutManager.primaryIndex, w = global.workspace_manager.get_active_workspace();
        return global.get_window_actors().map(a => a.meta_window)
            .filter(f => f && f.get_monitor() === m && !f.minimized && f.located_on_workspace(w) && f.window_type === Meta.WindowType.NORMAL && !cachee(f));
    }

    maj() {
        if (!this.ecran || !this.h)
            return;
        this.bloque = Main.sessionMode.isLocked || Main.sessionMode.currentMode !== 'user';
        const fs = this._fenetres(), dessus = fs.at(-1);
        const e = this.ecran, robot = !!dessus && android(dessus), trop = !!dessus && cadre(dessus).height > this.haut - e.y - Main.panel.height;
        const plein = robot ? trop : Main.layoutManager.primaryMonitor.inFullscreen || !!dessus && (dessus.maximized_vertically && dessus.maximized_horizontally || dessus.is_fullscreen());
        // Android bouge ses fenêtres sans prévenir le bureau : tant que l'une d'elles est devant, on regarde nous-mêmes.
        if (robot)
            this._guet ||= GLib.timeout_add(GLib.PRIORITY_LOW, 700, () => {
                this._guet = 0;
                this.maj();
                return GLib.SOURCE_REMOVE;
            });
        // Petit écran : une fenêtre trop haute pour tenir au-dessus du dock compte comme un plein écran,
        // sinon il couvre ses boutons.
        this.plein = plein || e.height < 1000 * this.S && trop;
        const cache = this.plein && !this.montre && !this.panneau && !this.retours.size;
        // Pour accueillir une fenêtre, il doit être là avant elle.
        this.anY.va({y: cache ? FUITE * this.S : 0}, this.retours.size ? [.26, 1] : vie().ui);
        this.anY.dessin(this.anY.s);
        this.seuil.visible = cache && !this.bloque;
        this._surveille(this.plein && this.montre);
        const x2 = this.x + this.l, bas = this.haut + 24 * this.S;
        const sur = !this.panneau && fs.some(f => {
            const r = cadre(f);
            return r.y + r.height > bas && r.x < x2 && r.x + r.width > this.x;
        });
        if (sur !== this.sur) {
            this.sur = sur;
            this.acteur[sur ? 'add_style_class_name' : 'remove_style_class_name']('sur');
            this._reflet();
        }
        let f = global.display.focus_window;
        while (f?.get_transient_for())
            f = f.get_transient_for();
        // L'appli qu'on vient de lancer compte déjà comme celle qu'on utilise.
        const actif = [...this.lances].at(-1) ?? (f && !f.minimized && !cachee(f) ? Shell.WindowTracker.get_default().get_window_app(f) : null);
        for (const [id, i] of this.par) {
            const ws = i.app.get_windows().filter(w => !cachee(w)), act = actif?.get_id() === id;
            const pt = !ws.length && !this.lances.has(i.app) || act && this.temoin === 'barre' ? 0 : this.temoin === 'point' ? act ? 1.4 : .8 : 1;
            i.place.va({pt}, vie().ui);
            i.point.opacity = ws.length && ws.every(w => w.minimized) ? 140 : 255;
        }
        const i = actif && this.par.get(actif.get_id());
        if (i && this.temoin !== 'point') {
            const x = i.place.s.x.to + i.taille / 2;
            if (!this.anP.s.op.to)
                this.anP.s.x.v = x;
            this.anP.va({x, op: 1}, vie().ui);
        } else {
            this.anP.va({op: 0}, [.25, 1]);
        }
        this.suivi?.(plein, actif);
        this.pauses?.maj();
    }

    _pastille(s) {
        const socle = this.temoin === 'socle', u = this.u, p = this.pastille;
        const l = socle ? 66 * u : (20 + Math.min(34, Math.abs(s.x.q) * .035)) * u;
        p.set_size(Math.round(l), Math.round((socle ? 66 : 6) * u));
        p.set_translation(this.anL.s.x.v + s.x.v - l / 2, (socle ? 5 : 70) * u, 0);
        p.set_pivot_point(.5, .5);
        p.scale_x = borne(s.op.v, 0, 1);
        p.opacity = 255 * borne(s.op.v, 0, 1);
    }

    // Une fenêtre rentre dans son icône : le dock sort pour l'accueillir, même devant un plein écran.
    accueille(vol) {
        if (this.retours.get(vol))
            GLib.source_remove(this.retours.get(vol));
        this.retours.set(vol, 0);
        this.maj();
    }

    // Elle est posée : il reste un instant, puis se cache s'il y a toujours un plein écran.
    raccompagne(vol) {
        if (this.retours.get(vol) !== 0)
            return;
        this.retours.set(vol, GLib.timeout_add(GLib.PRIORITY_DEFAULT, 450, () => {
            this.retours.delete(vol);
            this.maj();
            return GLib.SOURCE_REMOVE;
        }));
    }

    _rappelle() {
        if (this.montre || !this.plein)
            return;
        this.montre = true;
        this.maj();
    }

    // Tant que le dock est rappelé, on regarde où est la souris.
    _surveille(oui) {
        if (oui === !!this._garde)
            return;
        if (!oui) {
            this._garde.remove();
            this._garde = null;
            this._dehors = 0;
            if (!this.plein)
                this.montre = false;
            return;
        }
        this._dehors = 0;
        this._garde = getPointerWatcher().addWatch(90, (_x, y) => this._dehors = y < this.haut - 10 * this.S ? this._dehors || GLib.get_monotonic_time() : 0);
        this._sortie ||= GLib.timeout_add(GLib.PRIORITY_DEFAULT, 130, () => {
            const ouvert = this.menus.activeMenu?.isOpen;
            if (this._garde && this._dehors && !ouvert && GLib.get_monotonic_time() - this._dehors > 260000) {
                this.montre = false;
                this.maj();
            }
            if (this._garde)
                return GLib.SOURCE_CONTINUE;
            this._sortie = 0;
            return GLib.SOURCE_REMOVE;
        });
    }

    detruit() {
        global.window_group.set_size(-1, -1);
        for (const o of [AppFavorites.getAppFavorites(), Shell.AppSystem.get_default(), global.display, global.window_manager, global.workspace_manager,
            Main.layoutManager, this.contexte, Main.sessionMode, reglages.settings, St.Settings.get()])
            o.disconnectObject(this);
        if (this._tard)
            global.compositor.get_laters().remove(this._tard);
        this._garde?.remove();
        this._garde = null;
        if (this._sortie)
            GLib.source_remove(this._sortie);
        if (this._guet)
            GLib.source_remove(this._guet);
        for (const id of this.retours.values()) {
            if (id)
                GLib.source_remove(id);
        }
        this.retours.clear();
        for (const i of this._tous())
            i.detruit();
        for (const a of [this.anL, this.anY, this.anP])
            a.arrete();
        this.bulle.destroy();
        this.seuil.destroy();
        this.acteur.destroy();
    }
}
