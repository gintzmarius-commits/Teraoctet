import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as LoginDialog from 'resource:///org/gnome/shell/gdm/loginDialog.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import * as UserWidget from 'resource:///org/gnome/shell/ui/userWidget.js';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

import {Barre} from './barre.js';
import {Dock} from './dock.js';
import {LEGER, T} from './outils.js';
import {Recents} from './recents.js';
import {reglages, toutArreter} from './ressorts.js';
import {Tiroir} from './tiroir.js';
import {Vols} from './vols.js';

// earlyoom ne donne que le nom du programme, coupé à 15 lettres : on cherche l'appli qui va avec.
function memoirePleine(programme) {
    const p = programme.toLowerCase(), onglet = /^(isolated|privileged|web|webkit)/.test(p);
    const appli = onglet ? null : Shell.AppSystem.get_default().get_installed().find(i => i.should_show() &&
        ((i.get_executable() ?? '').split('/').pop().toLowerCase().startsWith(p) || i.get_id().toLowerCase().includes(p)));
    const nom = onglet ? T('Un onglet du navigateur', 'A browser tab') : appli?.get_display_name() ?? programme;
    Main.notify(T(`${nom} s'est fermé`, `${nom} was closed`), T('La mémoire était pleine. Tu peux le rouvrir.', 'Memory was full. You can open it again.'));
}

// Android ne reste pas allumé pour rien : il prend beaucoup de mémoire. Le délai laisse passer d'une fenêtre à l'autre.
// Le point compte : « Waydroid » tout court est la fenêtre d'essai qu'Android ouvre et referme en démarrant.
const android = f => /^waydroid\./i.test(f.get_wm_class() ?? '');
let extinction = 0;
function eteinsAndroid(f) {
    if (!android(f) || extinction)
        return;
    extinction = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 10, () => {
        extinction = 0;
        if (!global.get_window_actors().some(a => android(a.meta_window)))
            Gio.Subprocess.new(['/usr/bin/python3', '-I', '/usr/share/teraoctet/applis/externe.py', 'eteins'], Gio.SubprocessFlags.NONE);
        return GLib.SOURCE_REMOVE;
    });
}

export default class Teraoctet extends Extension {
    enable() {
        // Menus et fenêtres du système blancs, noirs seulement en thème sombre.
        Main.sessionMode.connectObject('updated', () => this._clair(), this);
        this._clair();

        // Écran de connexion : photo ronde au centre, nom dessous.
        if (Main.sessionMode.isGreeter) {
            this._injections = new InjectionManager();
            this._injections.overrideMethod(UserWidget.UserWidget.prototype, '_init', init => function (user) {
                init.call(this, user, Clutter.Orientation.VERTICAL);
            });
            this._injections.overrideMethod(LoginDialog.LoginDialog.prototype, '_showUserList', montrer => function () {
                montrer.call(this);
                this._notListedButton.x_align = Clutter.ActorAlign.CENTER;
            });
            // Le dossier personnel est privé : sans photo lisible, le T plutôt qu'une silhouette grise.
            this._injections.overrideMethod(UserWidget.Avatar.prototype, 'update', base => function () {
                const f = this._user?.get_icon_file();
                let lisible = false;
                try {
                    lisible = !!f && Gio.File.new_for_path(f).query_info('access::can-read', 0, null).get_attribute_boolean('access::can-read');
                } catch {
                    // Pas le droit de la lire.
                }
                if (lisible) {
                    base.call(this);
                    return;
                }
                // Le même style à chaque appel : GNOME rappelle cette méthode dès que le style change.
                const t = this._iconSize * St.ThemeContext.get_for_stage(global.stage).scale_factor;
                this.set_size(t, t);
                this.child = null;
                this.style = 'background-image: url("file:///usr/share/teraoctet/profil.png"); background-size: cover;';
            });
            // Quand GNOME démarre vite, la liste est déjà faite : on la refait à notre forme.
            const ecran = Main.screenShield?._dialog;
            if (ecran?._userList) {
                for (const {user} of Object.values(ecran._userList._items))
                    ecran._userList.addUser(user);
                ecran._notListedButton.x_align = Clutter.ActorAlign.CENTER;
            }
            return;
        }

        // Sans ce message, une appli disparaîtrait sans explication (voir teraoctet-memoire).
        this._memoire = Gio.DBus.system.signal_subscribe(null, 'net.nuetzlich.SystemNotifications', 'Notify', '/', null, Gio.DBusSignalFlags.NONE, (_c, _e, _o, _i, _s, v) => {
            const programme = v.deepUnpack()[1]?.match(/^Low memory! Killing process \d+ (.+)$/)?.[1];
            if (programme)
                memoirePleine(programme);
        });

        global.display.connectObject('window-created', (_d, f) => f.connectObject('unmanaged', () => eteinsAndroid(f), this), this);

        // GNOME coupe ses animations sans carte graphique (machine virtuelle) : on les garde.
        this._sansGpu = !LEGER && !global.backend.is_rendering_hardware_accelerated();
        if (this._sansGpu)
            St.Settings.get().uninhibit_animations();

        reglages.settings = new Gio.Settings({schema_id: 'org.teraoctet'});
        this.dock = new Dock({tiroir: () => this.tiroir.bascule()});
        this.vols = new Vols(this.dock);
        this.tiroir = new Tiroir(this.dock);
        this.recents = new Recents(this.dock, this.vols);
        this.barre = new Barre(this.dock, this.recents);
        this.tiroir.avant = () => this.recents.ferme();
        this.recents.avant = () => {
            this.tiroir.ferme();
            this.vols.renonce();
        };

        // La vue d'ensemble de GNOME laisse la place au tiroir et à « toutes les fenêtres ».
        const o = Main.overview;
        o.toggle = () => this.recents.ouvert ? this.recents.ferme() : this.tiroir.bascule();
        o.show = etat => etat === 2 ? this.tiroir.ouvre() : this.recents.ouvre();
        o.showApps = () => this.tiroir.ouvre();
        if (o._swipeTracker)
            o._swipeTracker.enabled = false;
        // Disque lent : GNOME a pu l'ouvrir avant que nous soyons chargés. On la ferme d'un coup : animée, elle laisse
        // une vieille image à l'écran. Jamais pendant l'animation de démarrage : GNOME plante.
        const bureau = () => {
            St.Settings.get().inhibit_animations();
            o.hide();
            St.Settings.get().uninhibit_animations();
        };
        // Le bureau d'abord : sans cela, la session s'ouvre sur la vue d'ensemble.
        if (Main.layoutManager._startingUp) {
            this._avait = Main.sessionMode.hasOverview;
            Main.sessionMode.hasOverview = false;
            Main.layoutManager.connectObject('startup-complete', () => {
                Main.sessionMode.hasOverview = this._avait;
                bureau();
                this.dock.maj();
            }, this);
        } else {
            bureau();
        }
    }

    _clair() {
        if (Main.sessionMode.colorScheme === 'prefer-light')
            return;
        Main.sessionMode.colorScheme = 'prefer-light';
        St.Settings.get().notify('color-scheme');
    }

    disable() {
        // unlock-dialog : le verrouillage garde l'extension en marche, pour que le bureau revienne tel quel.
        Main.sessionMode.disconnectObject(this);
        Main.layoutManager.disconnectObject(this);
        this._injections?.clear();
        this._injections = null;
        if (!this.dock)
            return;
        Gio.DBus.system.signal_unsubscribe(this._memoire);
        global.display.disconnectObject(this);
        for (const n of ['toggle', 'show', 'showApps'])
            delete Main.overview[n];
        if (Main.overview._swipeTracker)
            Main.overview._swipeTracker.enabled = true;
        for (const m of [this.barre, this.recents, this.tiroir, this.vols, this.dock])
            m.detruit();
        this.barre = this.recents = this.tiroir = this.vols = this.dock = null;
        toutArreter();
        reglages.settings = null;
        if (this._sansGpu)
            St.Settings.get().inhibit_animations();
        this._sansGpu = false;
    }
}
