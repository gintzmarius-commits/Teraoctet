// La meme fenetre dans chaque technologie : l'heure qui change chaque seconde, et trois boutons.
#include <adwaita.h>
static gboolean tic(gpointer l) { GDateTime *d = g_date_time_new_now_local(); char *t = g_date_time_format(d, "%H:%M:%S"); gtk_label_set_text(l, t); g_free(t); g_date_time_unref(d); return TRUE; }
static void ouvre(GtkApplication *a) {
    GtkWidget *f = adw_application_window_new(a), *b = gtk_box_new(GTK_ORIENTATION_VERTICAL, 16), *l = gtk_label_new("");
    const char *noms[] = {"Alarme", "Minuteur", "Chronomètre"};
    gtk_widget_set_valign(b, GTK_ALIGN_CENTER);
    gtk_widget_add_css_class(l, "title-1");
    gtk_box_append(GTK_BOX(b), l);
    for (int i = 0; i < 3; i++) { GtkWidget *x = gtk_button_new_with_label(noms[i]); gtk_widget_set_halign(x, GTK_ALIGN_CENTER); gtk_box_append(GTK_BOX(b), x); }
    adw_application_window_set_content(ADW_APPLICATION_WINDOW(f), b);
    gtk_window_set_default_size(GTK_WINDOW(f), 480, 400);
    tic(l); g_timeout_add_seconds(1, tic, l); gtk_window_present(GTK_WINDOW(f));
}
int main(int n, char **v) { AdwApplication *a = adw_application_new(NULL, G_APPLICATION_NON_UNIQUE); g_signal_connect(a, "activate", G_CALLBACK(ouvre), NULL); return g_application_run(G_APPLICATION(a), n, v); }
