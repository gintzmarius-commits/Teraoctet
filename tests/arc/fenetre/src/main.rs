slint::slint! {
    import { Button } from "std-widgets.slint";
    export component Fenetre inherits Window {
        title: "Essai .arc";
        preferred-width: 480px; preferred-height: 320px;
        VerticalLayout { alignment: center; spacing: 16px;
            Text { text: "Je suis un .arc"; font-size: 32px; horizontal-alignment: center; }
            HorizontalLayout { alignment: center; Button { text: "Bonjour"; } }
        }
    }
}
fn main() {
    let f = Fenetre::new().unwrap();
    slint::set_xdg_app_id(std::env::var("ARC").unwrap_or("fr.exemple.Fenetre".into())).unwrap();
    f.run().unwrap();
}
