slint::slint! {
    import { Button } from "std-widgets.slint";
    export component Fenetre inherits Window {
        in property <string> heure;
        preferred-width: 480px; preferred-height: 400px;
        VerticalLayout { alignment: center; spacing: 16px;
            Text { text: root.heure; font-size: 32px; horizontal-alignment: center; }
            for n in ["Alarme", "Minuteur", "Chronomètre"]: HorizontalLayout { alignment: center; Button { text: n; } }
        }
    }
}
fn main() {
    let f = Fenetre::new().unwrap();
    let faible = f.as_weak();
    let tic = move || faible.unwrap().set_heure(chrono::Local::now().format("%H:%M:%S").to_string().into());
    tic();
    let t = slint::Timer::default();
    t.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(1), tic);
    f.run().unwrap();
}
