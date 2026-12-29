use iced::widget::{button, column, container, text};
use iced::{time, Element, Fill, Subscription};

struct Horloge(String);
#[derive(Debug, Clone)]
enum Message { Tic, Rien }
fn heure() -> String { chrono::Local::now().format("%H:%M:%S").to_string() }
fn change(h: &mut Horloge, m: Message) { if let Message::Tic = m { h.0 = heure() } }
fn vue(h: &Horloge) -> Element<'_, Message> {
    let b = |n| button(text(n)).on_press(Message::Rien);
    container(column![text(h.0.clone()).size(32), b("Alarme"), b("Minuteur"), b("Chronomètre")].spacing(16).align_x(iced::Center)).center(Fill).into()
}
fn main() -> iced::Result {
    iced::application(|| Horloge(heure()), change, vue)
        .subscription(|_| -> Subscription<Message> { time::every(time::Duration::from_secs(1)).map(|_| Message::Tic) })
        .window_size((480.0, 400.0)).run()
}
