// La barre du haut, les réglages rapides, les menus et l'écran de verrouillage.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import GObject from 'gi://GObject';
import St from 'gi://St';

import * as BackgroundMenu from 'resource:///org/gnome/shell/ui/backgroundMenu.js';
import * as BoxPointer from 'resource:///org/gnome/shell/ui/boxpointer.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as PanelMenu from 'resource:///org/gnome/shell/ui/panelMenu.js';
import * as PopupMenu from 'resource:///org/gnome/shell/ui/popupMenu.js';
import {QuickSettingsItem, QuickToggle} from 'resource:///org/gnome/shell/ui/quickSettings.js';
import * as UnlockDialog from 'resource:///org/gnome/shell/ui/unlockDialog.js';
import * as SystemActions from 'resource:///org/gnome/shell/misc/systemActions.js';
import {InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Anim, borne, fige, vie} from './ressorts.js';
import {T, ouvre, trait} from './outils.js';

const PARAMETRES = 'org.teraoctet.Parametres.desktop', BOUTIQUE = 'org.teraoctet.Boutique.desktop';

const Bloc = GObject.registerClass(
class TeraoctetBloc extends QuickSettingsItem {
    _init(enfant) {
        super._init({style_class: 'teraoctet-notifs', reactive: false, can_focus: false, child: enfant});
    }
});

export class Barre {
    constructor(dock, recents) {
        this.dock = dock;
        this.recents = recents;
        const p = this.p = Main.panel, actions = SystemActions.getDefault();

        this.t = new PanelMenu.Button(0, 'Teraoctet');
        this.t.add_child(new St.Icon({gicon: trait('t'), style_class: 'system-status-icon'}));
        for (const l of [
            [T('À propos de Teraoctet', 'About Teraoctet'), () => ouvre(PARAMETRES, 'infos')],
            [T('Paramètres', 'Settings'), () => ouvre(PARAMETRES)],
            [T('Boutique', 'Store'), () => ouvre(BOUTIQUE)],
            null,
            [T('Verrouiller', 'Lock'), () => actions.activateLockScreen()],
            [T('Mettre en veille', 'Suspend'), () => actions.activateSuspend()],
            [T('Redémarrer…', 'Restart…'), () => actions.activateRestart()],
            [T('Éteindre…', 'Shut Down…'), () => actions.activatePowerOff()],
        ]) {
            if (l)
                this.t.menu.addAction(...l);
            else
                this.t.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());
        }
        p.addToStatusArea('teraoctet-menu', this.t, 0, 'left');

        this.nom = new PanelMenu.Button(0, T('Appli en cours', 'Current app'), true);
        this.nom.set({reactive: false, can_focus: false});
        this.nom.add_style_class_name('teraoctet-nom');
        this.titre = new St.Label({y_align: Clutter.ActorAlign.CENTER, text: T('Bureau', 'Desktop')});
        this.nom.add_child(this.titre);
        p.addToStatusArea('teraoctet-nom', this.nom, 1, 'left');

        this.vues = new PanelMenu.Button(0, T('Voir toutes les fenêtres', 'Show all windows'), true);
        this.vues.add_child(new St.Icon({gicon: trait('fenetres'), style_class: 'system-status-icon'}));
        const clic = (_a, e) => {
            if (e.type() !== Clutter.EventType.BUTTON_PRESS && e.type() !== Clutter.EventType.TOUCH_BEGIN)
                return Clutter.EVENT_PROPAGATE;
            recents.bascule();
            return Clutter.EVENT_STOP;
        };
        this.vues.connect('button-press-event', clic);
        this.vues.connect('touch-event', clic);
        p.addToStatusArea('teraoctet-vues', this.vues, 2, 'left');

        // L'heure rejoint les autres signes de droite, dans un seul bouton.
        this.heure = new St.Label({style_class: 'teraoctet-heure', y_align: Clutter.ActorAlign.CENTER});
        p.statusArea.dateMenu._clock.bind_property('clock', this.heure, 'text', GObject.BindingFlags.SYNC_CREATE);
        this.essais = 0;
        this.attente = GLib.timeout_add(GLib.PRIORITY_DEFAULT, 150, () => {
            const q = p.statusArea.quickSettings;
            if (!q?._backgroundApps && ++this.essais < 80)
                return GLib.SOURCE_CONTINUE;
            this.attente = 0;
            if (q?._backgroundApps) {
                try {
                    this._rapides(q);
                } catch (e) {
                    logError(e, 'Teraoctet : réglages rapides');
                }
            }
            return GLib.SOURCE_REMOVE;
        });

        dock.suivi = (plein, actif) => {
            this.titre.text = actif?.get_name() ?? T('Bureau', 'Desktop');
            const oui = plein && !dock.panneau;
            p[oui ? 'add_style_class_name' : 'remove_style_class_name']('teraoctet-plein');
        };
        Main.sessionMode.connectObject('updated', () => this._session(), this);
        this._session();
        Main.messageTray.bannerAlignment = Clutter.ActorAlign.END;

        this.injections = new InjectionManager();
        this._menus();
        this._verrou();
    }

    _session() {
        const u = Main.sessionMode.currentMode === 'user';
        for (const b of [this.t, this.nom, this.vues])
            b.container.visible = u;
        this.heure.visible = u;
        this.p.statusArea.activities?.container.hide();
        this.p.statusArea.dateMenu?.container.hide();
    }

    // Six tuiles, deux curseurs, puis les notifications.
    _rapides(q) {
        q._indicators.add_child(this.heure);
        const g = q.menu._grid, items = i => i?.quickSettingsItems ?? [];
        for (const i of [q._system, q._darkMode, q._powerProfiles, q._rfkill, q._unsafeMode].flatMap(items))
            g.remove_child(i);

        const nuit = items(q._nightLight)[0];
        if (nuit)
            nuit.title = T('Confort des yeux', 'Night Light');
        const notes = new Gio.Settings({schema_id: 'org.gnome.desktop.notifications'});
        const silence = new QuickToggle({title: 'Silence', gicon: trait('cloche'), toggleMode: true});
        notes.bind('show-banners', silence, 'checked', Gio.SettingsBindFlags.INVERT_BOOLEAN);
        this.notes = notes;
        const bouton = (title, icone, f) => {
            const b = new QuickToggle({title, gicon: trait(icone)});
            b.connect('clicked', () => {
                q.menu.close(BoxPointer.PopupAnimation.FADE);
                f();
            });
            return b;
        };
        const verrou = bouton(T('Verrouiller', 'Lock'), 'verrou', () => SystemActions.getDefault().activateLockScreen());
        const regl = bouton(T('Paramètres', 'Settings'), 'reglages', () => ouvre(PARAMETRES));
        for (const b of [silence, verrou, regl])
            q.menu.addItem(b);

        const liste = this.p.statusArea.dateMenu._messageList;
        liste.get_parent().remove_child(liste);
        liste._dndButton.hide();
        liste._dndButton.get_previous_sibling()?.hide();
        liste._messageView.bind_property('can-clear', liste._clearButton, 'visible', GObject.BindingFlags.SYNC_CREATE);
        const bloc = new Bloc(liste);
        q.menu.addItem(bloc, 2);

        // L'ordre des enfants fait l'ordre à l'écran.
        const ordre = [q._network, q._bluetooth].flatMap(items);
        ordre.push(nuit, silence, verrou, regl, ...[q._autoRotate, q._backlight].flatMap(items), ...[q._brightness, q._volumeOutput, q._volumeInput].flatMap(items), bloc);
        for (const i of ordre.filter(Boolean))
            g.set_child_above_sibling(i, null);
    }

    _menus() {
        // Les menus sortent de leur bouton avec un ressort.
        const P = BoxPointer.BoxPointer.prototype;
        this.injections.overrideMethod(P, 'open', base => function (animate, fini) {
            const cache = !this.visible || this.opacity === 0;
            base.call(this, animate, fini);
            if (fige() || !(animate & BoxPointer.PopupAnimation.FULL))
                return;
            const min = this.bin.get_child()?.has_style_class_name?.('quick-settings') ? .7 : .6;
            this._teraoctet ??= new Anim({pp: 0}, s => {
                if (!this.get_stage())
                    return;
                const k = Math.max(.01, this._teraMin + (1 - this._teraMin) * s.pp.v);
                const src = this._sourceActor;
                let px = .5;
                if (src?.get_stage() && this.width) {
                    const [x] = src.get_transformed_position(), [w] = src.get_transformed_size();
                    const [bx] = this.get_parent().get_transformed_position();
                    px = borne((x + w / 2 - bx - this.x) / this.width, 0, 1);
                }
                this.set_pivot_point(px, this._arrowSide === St.Side.BOTTOM ? 1 : 0);
                this.scale_x = this.scale_y = k;
            });
            this._teraMin = min;
            if (cache)
                this._teraoctet.pose({pp: 0});
            this._teraoctet.va({pp: 1}, vie().open);
        });
        this.injections.overrideMethod(P, 'close', base => function (animate, fini) {
            if (this.visible && this._teraoctet && !fige() && animate & BoxPointer.PopupAnimation.FULL)
                this._teraoctet.va({pp: .3}, [.26, 1]);
            base.call(this, animate, fini);
        });

        // Clic droit sur le bureau.
        const recents = this.recents;
        this.injections.overrideMethod(BackgroundMenu.BackgroundMenu.prototype, 'open', base => function (animate) {
            if (!this._teraoctet) {
                this._teraoctet = true;
                this.removeAll();
                this.addAction(T('Changer le fond d’écran', 'Change Wallpaper'), () => ouvre(PARAMETRES, 'fond'));
                this.addAction(T('Régler le dock', 'Dock Settings'), () => ouvre(PARAMETRES, 'dock'));
                this.addAction(T('Toutes les fenêtres', 'All Windows'), () => recents.ouvre());
            }
            base.call(this, animate);
        });
    }

    // La date au-dessus d'une grande heure, le fond net ; le flou n'arrive qu'avec le mot de passe.
    _verrou() {
        this.injections.overrideMethod(UnlockDialog.UnlockDialog.prototype, '_init', base => function (...a) {
            base.call(this, ...a);
            const h = this._clock;
            h.set_child_below_sibling(h._date, h._time);
        });
        this.injections.overrideMethod(UnlockDialog.UnlockDialog.prototype, '_setTransitionProgress', base => function (v) {
            base.call(this, v);
            this._teraV = v;
            this._updateBackgroundEffects();
        });
        this.injections.overrideMethod(UnlockDialog.UnlockDialog.prototype, '_updateBackgroundEffects', () => function () {
            const v = this._teraV ?? 0, {scaleFactor} = St.ThemeContext.get_for_stage(global.stage);
            for (const w of this._backgroundGroup ?? [])
                w.get_effect('blur')?.set({brightness: 1 - .3 * v, radius: Math.round(80 * v * scaleFactor)});
        });
    }

    detruit() {
        if (this.attente)
            GLib.source_remove(this.attente);
        Main.sessionMode.disconnectObject(this);
        this.dock.suivi = null;
        this.injections.clear();
        this.heure.destroy();
        for (const b of [this.t, this.nom, this.vues])
            b.destroy();
        this.p.remove_style_class_name('teraoctet-plein');
        Main.messageTray.bannerAlignment = Clutter.ActorAlign.CENTER;
        if (Main.sessionMode.currentMode === 'user') {
            this.p.statusArea.activities?.container.show();
            this.p.statusArea.dateMenu?.container.show();
        }
    }
}
