import Clutter from 'gi://Clutter';
import GLib from 'gi://GLib';
import St from 'gi://St';

import * as AppDisplay from 'resource:///org/gnome/shell/ui/appDisplay.js';
import * as Main from 'resource:///org/gnome/shell/ui/main.js';
import {Extension, InjectionManager} from 'resource:///org/gnome/shell/extensions/extension.js';

const OUVERTURE_MS = 280;

// L'icone cliquee saute deux fois, au lieu du zoom qui s'efface de GNOME.
function rebond(icone, hauteur, reste) {
    icone.ease({
        translation_y: -hauteur,
        duration: 170,
        mode: Clutter.AnimationMode.EASE_OUT_QUAD,
        onComplete: () => icone.ease({
            translation_y: 0,
            duration: 170,
            mode: Clutter.AnimationMode.EASE_IN_QUAD,
            onComplete: () => {
                if (reste > 0)
                    rebond(icone, hauteur / 2, reste - 1);
            },
        }),
    });
}

export default class Teraoctet extends Extension {
    enable() {
        // Sur l'ecran de connexion, seule la feuille de style sert.
        if (Main.sessionMode.isGreeter)
            return;

        // Mode de secours (carte graphique mal reconnue) : ni flou ni animations.
        const [, cmdline] = GLib.file_get_contents('/proc/cmdline');
        const secours = new TextDecoder().decode(cmdline).includes('nomodeset');
        // Le bureau d'abord : la vue d'ensemble s'ouvre parfois malgre le reglage du dock.
        this._pretId = Main.layoutManager.connect('startup-complete', () => {
            Main.overview.hide();
            if (secours)
                Main.extensionManager.disableExtension('blur-my-shell@aunetx');
        });

        // GNOME coupe ses animations sans carte graphique (machine virtuelle) : on les garde.
        this._sansGpu = !secours && !global.backend.is_rendering_hardware_accelerated();
        if (this._sansGpu)
            St.Settings.get().uninhibit_animations();

        this._injections = new InjectionManager();
        this._injections.overrideMethod(AppDisplay.AppIcon.prototype, 'animateLaunch', () => function () {
            rebond(this.icon, 12, 1);
        });

        // GNOME fait surgir les fenetres d'un point en bas : on les ouvre depuis leur centre.
        // Il prepare l'etat de depart avant ce signal et lance l'animation juste apres.
        this._mapId = global.window_manager.connect('map', (_wm, actor) => {
            if (!Main.wm._mapping.has(actor))
                return;
            actor.set_pivot_point(0.5, 0.5);
            actor.scale_x = actor.scale_y = 0.9;
            actor.ease = params => {
                delete actor.ease;
                actor.ease({
                    ...params,
                    duration: OUVERTURE_MS,
                    mode: Clutter.AnimationMode.EASE_OUT_QUINT,
                });
            };
        });
    }

    disable() {
        if (this._pretId)
            Main.layoutManager.disconnect(this._pretId);
        this._pretId = null;
        if (this._sansGpu)
            St.Settings.get().inhibit_animations();
        this._sansGpu = false;
        if (this._mapId)
            global.window_manager.disconnect(this._mapId);
        this._mapId = null;
        this._injections?.clear();
        this._injections = null;
    }
}
