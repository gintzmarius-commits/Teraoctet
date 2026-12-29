// Toutes les applis : un panneau blanc qui sort de son icône dans le dock.
import Clutter from 'gi://Clutter';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {ensureActorVisibleInScrollView} from 'resource:///org/gnome/shell/misc/animationUtils.js';

import {Anim, borne, fige, vie} from './ressorts.js';
import {T, image, menuAppli, trait} from './outils.js';

const LARGE = 830, COLS = 6;
const simple = t => t.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase();

export class Tiroir {
    constructor(dock) {
        this.dock = dock;
        this.ouvert = false;
        this.cases = null;
        this.fond = new St.Widget({reactive: true, visible: false});
        this.panneau = new St.BoxLayout({style_class: 'teraoctet-tiroir', orientation: Clutter.Orientation.VERTICAL, reactive: true});
        this.champ = new St.Entry({
            style_class: 'teraoctet-cherche', hint_text: T('Rechercher', 'Search'), can_focus: true, x_align: Clutter.ActorAlign.CENTER,
            primary_icon: new St.Icon({gicon: trait('loupe'), icon_size: 18}),
        });
        this.grille = new St.Viewport({style_class: 'teraoctet-grille', x_expand: true, layout_manager: new Clutter.GridLayout({column_homogeneous: true, row_spacing: 8})});
        this.vue = new St.ScrollView({x_expand: true, y_expand: true, overlay_scrollbars: true, hscrollbar_policy: St.PolicyType.NEVER, child: this.grille});
        this.rien = new St.Label({style_class: 'teraoctet-rien', text: T('Aucune appli à ce nom.', 'No app with that name.'), visible: false, x_align: Clutter.ActorAlign.CENTER, x_expand: true, y_expand: true});
        for (const a of [this.champ, this.vue, this.rien])
            this.panneau.add_child(a);
        this.fond.add_child(this.panneau);
        Main.uiGroup.insert_child_below(this.fond, dock.acteur);
        this.menus = new PopupMenu.PopupMenuManager(this.fond);

        this.an = new Anim({pp: 0}, s => {
            const v = s.pp.v;
            this.panneau.opacity = 255 * borne(v * 2.4, 0, 1);
            this.panneau.scale_x = this.panneau.scale_y = Math.max(.02, .12 + .88 * v);
        });
        this.fond.connect('button-press-event', (_a, e) => this._dehors(e));
        this.fond.connect('touch-event', (_a, e) => e.type() === Clutter.EventType.TOUCH_BEGIN ? this._dehors(e) : Clutter.EVENT_PROPAGATE);
        this.panneau.connect('button-press-event', () => Clutter.EVENT_STOP);
        this.fond.connect('key-press-event', (_a, e) => this._touche(e));
        this.champ.clutter_text.connect('text-changed', () => this._filtre());
        this.champ.clutter_text.connect('activate', () => this.lance(this.montrees[0]));
        const change = () => {
            this.cases = null;
            if (this.ouvert) {  // une appli vient d'arriver pendant qu'on cherche
                this._remplit();
                this._filtre();
            }
        };
        Shell.AppSystem.get_default().connectObject('installed-changed', change, this);
        St.Settings.get().connectObject('notify::gtk-icon-theme', change, this);
    }

    bascule() {
        this[this.ouvert ? 'ferme' : 'ouvre']();
    }

    _remplit() {
        this.grille.destroy_all_children();
        this.cases = Shell.AppSystem.get_default().get_installed()
            .filter(i => i.should_show())
            .map(i => ({id: i.get_id(), nom: i.get_name(), info: i, texte: simple([i.get_name(), i.get_generic_name() ?? '', ...i.get_keywords() ?? []].join(' '))}))
            .sort((a, b) => a.nom.localeCompare(b.nom));
        for (const c of this.cases) {
            const b = new St.BoxLayout({orientation: Clutter.Orientation.VERTICAL, style_class: 'teraoctet-case-boite'});
            c.image = image(c.info.get_icon() ?? c.info, Math.round(66 * this.K));
            c.image.set({x_align: Clutter.ActorAlign.CENTER, x_expand: true});
            c.image.set_pivot_point(.5, .5);
            const l = new St.Label({text: c.nom, x_align: Clutter.ActorAlign.CENTER});
            b.add_child(c.image);
            b.add_child(l);
            c.bouton = new St.Button({style_class: 'teraoctet-case', can_focus: true, track_hover: true, child: b, label_actor: l, x_expand: true});
            c.bouton.connect('clicked', () => this.lance(c));
            c.bouton.connect('button-press-event', (_b, e) => e.get_button() === 3 ? this._menu(c) : Clutter.EVENT_PROPAGATE);
            c.bouton.connect('key-focus-in', () => ensureActorVisibleInScrollView(this.vue, c.bouton));
            c.bouton.connect('notify::hover', () => c.image.ease({translation_y: c.bouton.hover ? -3 : 0, duration: 180, mode: Clutter.AnimationMode.EASE_OUT_QUAD}));
        }
    }

    _menu(c) {
        const app = Shell.AppSystem.get_default().lookup_app(c.id);
        if (app) {
            this.menu?.destroy();
            this.menu = menuAppli(c.bouton, St.Side.TOP, app);
            this.menu.connect('activate', () => this.ferme());
            this.menus.addMenu(this.menu);
            this.menu.open();
        }
        return Clutter.EVENT_STOP;
    }

    _filtre() {
        const q = simple(this.champ.text.trim()), lm = this.grille.layout_manager;
        const rang = c => simple(c.nom).startsWith(q) ? 0 : simple(c.nom).includes(q) ? 1 : 2;
        this.montrees = q ? this.cases.filter(c => c.texte.includes(q)).sort((a, b) => rang(a) - rang(b)) : this.cases;
        this.grille.remove_all_children();
        this.montrees.forEach((c, i) => lm.attach(c.bouton, i % COLS, Math.floor(i / COLS), 1, 1));
        // Garde six colonnes de même largeur, même avec une seule appli trouvée.
        for (let i = this.montrees.length; i < COLS; i++)
            lm.attach(new St.Widget({x_expand: true}), i, 0, 1, 1);
        this.vue.visible = this.montrees.length > 0;
        this.rien.visible = !this.montrees.length;
        this.vue.vadjustment.value = 0;
    }

    ouvre() {
        if (this.ouvert || !this.dock.present)
            return;
        this.avant?.();
        const e = Main.layoutManager.primaryMonitor, {S, K} = this.dock, dock = this.dock.haut - e.y;
        const l = Math.min(LARGE * K * S, e.width - 40 * S), h = Math.min((200 + 270 * K) * S, dock - 70 * S);  // Trois rangées ; les marges ne rétrécissent pas.
        const x = Math.round((e.width - l) / 2), y = Math.round(dock - 18 * S - h);
        this.fond.set_position(e.x, e.y);
        this.fond.set_size(e.width, e.height);
        this.panneau.set_position(x, y);
        this.panneau.set_size(l, h);
        if (!this.cases || this.K !== K) {
            this.K = K;
            this.panneau.style = `font-size: ${(11 * K).toFixed(1)}pt;`;
            this._remplit();
        }
        this.champ.text = '';
        this._filtre();
        this.fond.reactive = true;
        this.fond.show();
        this.grab = Main.pushModal(this.fond, {actionMode: Shell.ActionMode.OVERVIEW});
        this.ouvert = true;
        this.dock.panneau = true;
        this.dock.maj();
        const r = this.dock.applis.rect();
        this.panneau.set_pivot_point((r.x + r.w / 2 - e.x - x) / l, (r.y + r.h / 2 - e.y - y) / h);
        this.champ.grab_key_focus();
        this.an.va({pp: 1}, vie().open);
        this.an.dessin(this.an.s);
        if (!fige()) {
            this.montrees.slice(0, 30).forEach((c, i) => {
                const b = c.bouton;
                b.remove_all_transitions();
                b.set({translation_y: 40 * S, scale_x: .9, scale_y: .9, opacity: 0});
                b.set_pivot_point(.5, .5);
                b.ease({translation_y: 0, scale_x: 1, scale_y: 1, opacity: 255, delay: i * 14, duration: 420, mode: Clutter.AnimationMode.EASE_OUT_QUINT});
            });
        }
    }

    ferme() {
        if (!this.ouvert)
            return;
        this.ouvert = false;
        Main.popModal(this.grab);
        this.grab = null;
        this.fond.reactive = false;
        this.dock.panneau = false;
        this.dock.maj();
        this.an.va({pp: 0}, [.26, 1], () => this.fond.hide());
    }

    lance(c) {
        if (!c)
            return;
        const app = Shell.AppSystem.get_default().lookup_app(c.id);
        const [x, y] = c.image.get_transformed_position(), [w, h] = c.image.get_transformed_size();
        this.ferme();
        if (!app) {
            c.info.launch([], global.create_app_launch_context(0, -1));
            return;
        }
        if (app.get_n_windows())
            app.activate();
        else
            this.dock.lance(app, {x, y, w, h});
    }

    _dehors(e) {
        const i = this.dock.sous(...e.get_coords());
        this.ferme();
        if (i && i !== this.dock.applis)
            this.dock.clic(i, 1);
        return Clutter.EVENT_STOP;
    }

    _touche(e) {
        const k = e.get_key_symbol(), D = St.DirectionType;
        const sens = {[Clutter.KEY_Up]: D.UP, [Clutter.KEY_Down]: D.DOWN, [Clutter.KEY_Left]: D.LEFT, [Clutter.KEY_Right]: D.RIGHT, [Clutter.KEY_Tab]: D.TAB_FORWARD, [Clutter.KEY_ISO_Left_Tab]: D.TAB_BACKWARD}[k];
        if (k === Clutter.KEY_Escape) {
            this.ferme();
            return Clutter.EVENT_STOP;
        }
        if (sens === undefined)
            return Clutter.EVENT_PROPAGATE;
        const ici = global.stage.key_focus, dedans = this.grille.contains(ici);
        if (!this.grille.navigate_focus(dedans ? ici : null, dedans ? sens : D.TAB_FORWARD, false) && dedans)
            this.champ.grab_key_focus();
        return Clutter.EVENT_STOP;
    }

    detruit() {
        this.ferme();
        this.menu?.destroy();
        this.an.arrete();
        Shell.AppSystem.get_default().disconnectObject(this);
        St.Settings.get().disconnectObject(this);
        this.fond.destroy();
    }
}
