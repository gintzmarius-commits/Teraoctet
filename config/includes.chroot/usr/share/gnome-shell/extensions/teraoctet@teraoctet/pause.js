// Une appli .arc qu'on ne voit plus est mise en pause. « arc pause » vérifie d'abord qu'elle ne fait rien d'utile (arc/src/pause.rs) ;
// fermer son entrée réveille l'appli aussitôt, et si le bureau plante, l'entrée se ferme toute seule.
import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';

import * as Main from 'resource:///org/gnome/shell/ui/main.js';

const DELAI = 5; // secondes : on passe souvent d'une fenêtre à l'autre

export class Pauses {
    constructor(dock) {
        this.dock = dock;
        this.cachees = new Map(); // numéro du processus -> {attente, arc}
        this.connues = new WeakMap(); // fenêtre -> identifiant de l'appli .arc, ou null
        this.copie = null; // celle qui tient le dernier « copier » : en pause, elle bloquerait le « coller » des autres
        global.display.get_selection().connectObject('owner-changed', (_s, type) => {
            if (type !== Meta.SelectionType.SELECTION_CLIPBOARD)
                return;
            const f = global.display.focus_window;
            this.copie = f && this._arc(f);
            this.maj();
        }, this);
        Main.messageTray.connectObject('source-added', () => this.maj(), 'source-removed', () => this.maj(), this);
    }

    _arc(f) {
        if (!this.connues.has(f)) {
            let id = null;
            try {
                const [, t] = GLib.file_get_contents(`/proc/${f.get_pid()}/cgroup`);
                id = new TextDecoder().decode(t).match(/\/app-arc-([\w.]+)-\d+\.scope$/m)?.[1] ?? null;
            } catch {
                // Elle vient de se fermer.
            }
            this.connues.set(f, id);
        }
        return this.connues.get(f);
    }

    // Appelée par le dock à chaque changement des fenêtres.
    maj() {
        // Dans « toutes les fenêtres » et les menus, on peut lui demander de se fermer : elle doit pouvoir répondre.
        const toutes = this.dock.panneau || this.dock.menus.activeMenu;
        const w = global.workspace_manager.get_active_workspace(), couverts = new Set(), applis = new Map();
        for (const f of global.get_window_actors().map(a => a.meta_window).reverse()) {
            const vue = !f.minimized && f.located_on_workspace(w) && !couverts.has(f.get_monitor());
            if (vue && (f.is_fullscreen() || f.maximized_horizontally && f.maximized_vertically))
                couverts.add(f.get_monitor());
            const id = this._arc(f);
            if (id && (vue || toutes || !applis.has(f.get_pid())))
                applis.set(f.get_pid(), {id, vue: vue || toutes});
        }
        const attendues = new Set(Main.messageTray.getSources().map(s => s._appId ?? s.app?.get_id()?.replace(/\.desktop$/, '')));
        for (const [pid, {id, vue}] of applis) {
            if (vue || id === this.copie || attendues.has(id))
                this._reveille(pid);
            else if (!this.cachees.has(pid))
                this._endort(pid);
        }
        for (const pid of [...this.cachees.keys()]) {
            if (!applis.has(pid))
                this._reveille(pid);
        }
    }

    _endort(pid) {
        const e = {arc: null, attente: 0};
        e.attente = GLib.timeout_add_seconds(GLib.PRIORITY_LOW, DELAI, () => {
            e.attente = 0;
            try {
                e.arc = Gio.Subprocess.new(['/usr/bin/arc', 'pause', `${pid}`], Gio.SubprocessFlags.STDIN_PIPE);
            } catch (x) {
                logError(x, 'Teraoctet');
            }
            return GLib.SOURCE_REMOVE;
        });
        this.cachees.set(pid, e);
    }

    _reveille(pid) {
        const e = this.cachees.get(pid);
        if (!e)
            return;
        if (e.attente)
            GLib.source_remove(e.attente);
        e.arc?.get_stdin_pipe().close(null);
        this.cachees.delete(pid);
    }

    detruit() {
        global.display.get_selection().disconnectObject(this);
        Main.messageTray.disconnectObject(this);
        for (const pid of [...this.cachees.keys()])
            this._reveille(pid);
    }
}
