// Petits outils partagés : textes, icônes, ouverture des applis.
import Clutter from 'gi://Clutter';
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Shell from 'gi://Shell';
import St from 'gi://St';

import * as AppFavorites from 'resource:///org/gnome/shell/ui/appFavorites.js';
import {AppMenu} from 'resource:///org/gnome/shell/ui/appMenu.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const FR = GLib.get_language_names().some(l => l.startsWith('fr'));
export const T = (fr, en) => FR ? fr : en;
export const PARTAGE = '/usr/share/teraoctet';
export const LEGER = GLib.file_test('/run/teraoctet/leger', GLib.FileTest.EXISTS);

// Écrit par icones.py : nom d'icône -> [couleur du haut, couleur du bas, dessin].
let couleurs = null;
function table() {
    if (!couleurs) {
        try {
            const [, octets] = GLib.file_get_contents(`${PARTAGE}/couleurs.json`);
            couleurs = JSON.parse(new TextDecoder().decode(octets));
        } catch (e) {
            logError(e, 'Teraoctet : couleurs des icônes');
            couleurs = {};
        }
    }
    return couleurs;
}
// Le point compte : « Waydroid » tout court est la fenêtre d'essai qu'Android ouvre et referme en démarrant.
export const android = f => /^waydroid\./i.test(f.get_wm_class() ?? '');
export const cachee = f => f.skip_taskbar || f.get_wm_class() === 'Waydroid';

// Android donne à chaque appli une fenêtre grande comme l'écran, transparente autour. Son vrai cadre est celui des morceaux
// posés dessus ; le premier est le fond transparent.
export function cadre(f) {
    const bouts = [], cherche = a => a.get_n_children() ? a.get_children().forEach(cherche) : a.mapped && a.width > 1 && bouts.push(a);
    if (android(f) && f.get_compositor_private())
        cherche(f.get_compositor_private());
    if (bouts.length < 2)
        return f.get_frame_rect();
    const r = bouts.slice(1).map(a => [...a.get_transformed_position(), ...a.get_transformed_size()]);
    const x = Math.min(...r.map(b => b[0])), y = Math.min(...r.map(b => b[1]));
    return {x, y, width: Math.max(...r.map(b => b[0] + b[2])) - x, height: Math.max(...r.map(b => b[1] + b[3])) - y};
}

const rvb = c => [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255);

// Ce que Teraoctet sait d'une icône : null si l'appli apporte la sienne.
export function connue(gicon) {
    const nom = gicon?.get_names?.().find(n => table()[n]);
    if (!nom)
        return null;
    const [haut, bas, dessin] = table()[nom];
    return {haut: rvb(haut), bas: rvb(bas), dessin: Gio.FileIcon.new(Gio.File.new_for_path(`${PARTAGE}/motifs/${dessin}.svg`))};
}

export const gicon = nom => new Gio.ThemedIcon({name: nom});
export const trait = nom => gicon(`teraoctet-${nom}-symbolic`);

// L'icône d'une appli dans la forme de Teraoctet : la nôtre, ou la sienne posée sur un carreau blanc.
export function image(source, taille, classe = 'teraoctet-image') {
    const S = St.ThemeContext.get_for_stage(global.stage).scale_factor;
    const g = source.get_icon?.() ?? source, a = new Clutter.Actor({width: taille * S, height: taille * S});
    if (connue(g)) {
        a.add_child(new St.Icon({gicon: g, icon_size: taille, style_class: classe}));
        return a;
    }
    a.add_child(new St.Icon({gicon: gicon('teraoctet-carreau'), icon_size: taille, style_class: classe}));
    const n = Math.round(taille * .66);
    const i = new St.Icon({gicon: g, icon_size: n, fallback_icon_name: 'application-x-executable'});
    i.set_position(Math.round((taille - n) * S / 2), Math.round((taille - n) * S / 2));
    a.add_child(i);
    return a;
}

// Le menu d'une icône d'appli, dans le dock comme dans le tiroir.
export function menuAppli(bouton, cote, app) {
    const menu = new AppMenu(bouton, cote, {favoritesSection: true, showSingleWindows: true}), info = app.app_info;
    menu.setApp(app);
    menu.connect('open-state-changed', (_m, o) => {
        if (o)
            menu._toggleFavoriteItem.label.text = AppFavorites.getAppFavorites().isFavorite(app.get_id()) ? T('Retirer du dock', 'Remove from Dock') : T('Garder dans le dock', 'Keep in Dock');
    });
    // La Boutique s'en occupe, pour ses applis comme pour celles de la zone externe.
    const native = info?.get_string('X-Teraoctet-Arc');
    const cle = native ? `arc:${native}` : info?.get_string('X-Teraoctet-Externe') ?? info?.get_string('X-Flatpak');
    if (cle)
        menu.addAction(T('Désinstaller', 'Uninstall'), () => ouvre('org.teraoctet.Boutique.desktop', `enleve:${cle}`));
    menu.actor.add_style_class_name('teraoctet-menu');
    menu.actor.hide();
    Main.uiGroup.add_child(menu.actor);
    return menu;
}

export const appli = id => Shell.AppSystem.get_default().lookup_app(id);

// Ouvre une appli de Teraoctet à une page précise (Paramètres, Boutique).
export function ouvre(id, page = null) {
    const app = appli(id);
    if (!app)
        return;
    if (!page) {
        app.activate();
        return;
    }
    try {
        const ctx = global.create_app_launch_context(0, -1);
        Gio.AppInfo.create_from_commandline(`${app.get_app_info().get_executable()} ${page}`, null, Gio.AppInfoCreateFlags.SUPPORTS_STARTUP_NOTIFICATION).launch([], ctx);
    } catch (e) {
        logError(e, 'Teraoctet');
    }
}
