// Toutes les fenêtres, côte à côte sur le fond assombri.
import Clutter from 'gi://Clutter';
import Meta from 'gi://Meta';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {SwipeTracker} from 'resource:///org/gnome/shell/ui/swipeTracker.js';

import {fige, vie} from './ressorts.js';
import {T, image} from './outils.js';

const ECART = 44, MARGE = 70, ROND = 20;

export class Recents {
    constructor(dock, vols) {
        this.dock = dock;
        this.vols = vols;
        this.ouvert = false;
        this.fond = new St.Widget({reactive: true, visible: false});
        this.voile = new St.Widget({style_class: 'teraoctet-voile', opacity: 0});
        this.couche = new Clutter.Actor();
        this.noms = new Clutter.Actor();
        for (const a of [this.voile, this.couche, this.noms])
            this.fond.add_child(a);
        Main.uiGroup.insert_child_below(this.fond, dock.acteur);
        this.fond.connect('button-press-event', (_a, e) => this._dehors(e));
        this.fond.connect('touch-event', (_a, e) => e.type() === Clutter.EventType.TOUCH_BEGIN ? this._dehors(e) : Clutter.EVENT_PROPAGATE);
        this.fond.connect('key-press-event', (_a, e) => {
            const k = e.get_key_symbol(), D = St.DirectionType;
            if (k === Clutter.KEY_Escape) {
                this.ferme();
                return Clutter.EVENT_STOP;
            }
            const sens = {[Clutter.KEY_Left]: D.LEFT, [Clutter.KEY_Right]: D.RIGHT, [Clutter.KEY_Tab]: D.TAB_FORWARD, [Clutter.KEY_ISO_Left_Tab]: D.TAB_BACKWARD}[k];
            if (sens === undefined)
                return Clutter.EVENT_PROPAGATE;
            const l = this.noms.get_children().filter(b => b.can_focus), i = l.indexOf(global.stage.key_focus), pas = sens === D.LEFT || sens === D.TAB_BACKWARD ? -1 : 1;
            l.at((i + pas) % l.length)?.grab_key_focus();
            return Clutter.EVENT_STOP;
        });
        // Trois doigts vers le haut sur le pavé tactile.
        this.geste = new SwipeTracker(global.stage, Clutter.Orientation.VERTICAL, Shell.ActionMode.NORMAL | Shell.ActionMode.OVERVIEW, {allowDrag: false, allowScroll: false});
        this.geste.orientation = Clutter.Orientation.VERTICAL;
        this.geste.connect('begin', t => t.confirmSwipe(global.screen_height, [0, 1], this.ouvert ? 1 : 0, this.ouvert ? 1 : 0));
        this.geste.connect('end', (_t, _d, fin) => this[fin > .5 ? 'ouvre' : 'ferme']());
    }

    bascule() {
        this[this.ouvert ? 'ferme' : 'ouvre']();
    }

    ouvre() {
        if (this.ouvert || !this.dock.present)
            return;
        this.avant?.();
        const e = Main.layoutManager.primaryMonitor, S = this.dock.S, w = global.workspace_manager.get_active_workspace();
        this.fond.set_position(e.x, e.y);
        this.fond.set_size(e.width, e.height);
        this.voile.set_size(e.width, e.height);
        this.couche.set_position(-e.x, -e.y);
        this.noms.destroy_all_children();
        this.fond.reactive = true;
        this.fond.show();
        this.grab = Main.pushModal(this.fond, {actionMode: Shell.ActionMode.OVERVIEW});
        this.ouvert = true;
        this.dock.panneau = true;
        this.dock.maj();
        this.voile.ease({opacity: 255, duration: 260, mode: Clutter.AnimationMode.EASE_OUT_QUAD});

        const liste = global.display.get_tab_list(Meta.TabList.NORMAL, w).filter(f => f.window_type === Meta.WindowType.NORMAL && f.get_compositor_private());
        const cases = liste.map(f => {
            const b = f.get_frame_rect();
            return {f, b, k: Math.min(.6, e.height * .5 / b.height)};
        }).filter(c => c.b.width && c.b.height);
        const vides = ECART * S * (cases.length - 1), tot = cases.reduce((s, c) => s + c.b.width * c.k, 0);
        const z = Math.min(1, (e.width - 2 * MARGE * S - vides) / tot);
        let x = (e.width - tot * z - vides) / 2;
        this.vues = [];
        cases.forEach(({f, b, k}, i) => {
            const l = b.width * k * z, h = b.height * k * z, y = (e.height - 60 * S - h) / 2 + 10 * S;
            const v = this.vols.vue(f, this.couche, {x: e.x + x, y: e.y + y, w: l, h, r: ROND * S});
            if (v)
                this.vues.push(v);
            this._nom(f, x, y, l, h, i);
            x += l + ECART * S;
        });
        // La fenêtre active passe devant pendant le mouvement.
        for (const v of [...this.vues].reverse())
            v.etage(this.couche);
        if (!cases.length) {
            const l = new St.Label({style_class: 'teraoctet-vide', text: T('Aucune fenêtre ouverte', 'No open windows')});
            this.noms.add_child(l);
            const [, lw] = l.get_preferred_width(-1);
            l.set_position(Math.round((e.width - lw) / 2), Math.round(e.height * .42));
        }
    }

    _nom(f, x, y, l, h, i) {
        const S = this.dock.S, app = Shell.WindowTracker.get_default().get_window_app(f);
        const b = new St.Button({style_class: 'teraoctet-vue', can_focus: true, track_hover: true, accessible_name: f.title ?? '', button_mask: St.ButtonMask.ONE | St.ButtonMask.TWO});
        b.set_position(Math.round(x), Math.round(y));
        b.set_size(Math.round(l), Math.round(h));
        b.connect('clicked', (_b, n) => {
            if (n === 2) {
                f.delete(global.get_current_time());
                this.ferme();
            } else {
                this.ferme(f);
            }
        });
        const t = new St.BoxLayout({style_class: 'teraoctet-vue-nom', opacity: 0});
        t.add_child(image(app?.get_icon() ?? f, 32));
        if (l > 170 * S)
            t.add_child(new St.Label({text: app?.get_name() ?? f.title ?? '', y_align: Clutter.ActorAlign.CENTER}));
        this.noms.add_child(b);
        this.noms.add_child(t);
        const [, tw] = t.get_preferred_width(-1);
        t.set_position(Math.round(x + l / 2 - tw / 2), Math.round(y - 46 * S));
        t.translation_y = fige() ? 0 : 14 * S;
        t.ease({opacity: 255, translation_y: 0, delay: 60 + i * 30, duration: 320, mode: Clutter.AnimationMode.EASE_OUT_QUINT});
    }

    ferme(choix = null) {
        if (!this.ouvert)
            return;
        this.ouvert = false;
        Main.popModal(this.grab);
        this.grab = null;
        this.fond.reactive = false;
        this.noms.destroy_all_children();
        this.dock.panneau = false;
        if (choix && !choix.minimized)
            Main.activateWindow(choix);
        // La fenêtre choisie revient au-dessus des autres.
        for (const v of [...this.vues].reverse().sort((a, b) => (a.fen === choix) - (b.fen === choix)))
            this.vols.rend(v, v.fen === choix);
        if (choix?.minimized)
            Main.activateWindow(choix);
        this.vues = [];
        this.dock.maj();
        this.voile.ease({
            opacity: 0, duration: 240, mode: Clutter.AnimationMode.EASE_OUT_QUAD,
            onComplete: () => {
                if (!this.ouvert)
                    this.fond.hide();
            },
        });
    }

    _dehors(e) {
        const i = this.dock.sous(...e.get_coords());
        this.ferme();
        if (i)
            this.dock.clic(i, 1);
        return Clutter.EVENT_STOP;
    }

    detruit() {
        this.ferme();
        this.geste.destroy?.();
        this.fond.destroy();
    }
}
