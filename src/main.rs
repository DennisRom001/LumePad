#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use iced::{futures::channel::mpsc::UnboundedReceiver, system, window, Size, Subscription, Task};
use lume_pad::{
    app::{events, App, Message},
    platform::{
        self,
        instance::{claim, Instance},
        Request,
    },
    ui::fonts,
};
use std::{path::PathBuf, sync::Mutex};

/// Lo que pide el sistema con la app abierta; lo recoge la suscripción al empezar.
static REQUESTS: Mutex<Option<UnboundedReceiver<Request>>> = Mutex::new(None);

fn requests() -> impl iced::futures::Stream<Item = Message> {
    use iced::futures::{stream, StreamExt};
    let waiting = REQUESTS.lock().ok().and_then(|mut r| r.take());
    stream::iter(waiting)
        .flatten()
        .map(|request| match request {
            Request::Open(files) => Message::Summoned(files),
            Request::Quit => Message::CloseWindow,
        })
}

/// Lo que envían otras instancias; lo recoge la suscripción al empezar.
static SUMMONS: Mutex<Option<UnboundedReceiver<Vec<PathBuf>>>> = Mutex::new(None);

fn summons() -> impl iced::futures::Stream<Item = Message> {
    use iced::futures::{stream, StreamExt};
    let waiting = SUMMONS.lock().ok().and_then(|mut s| s.take());
    match waiting {
        Some(waiting) => waiting.map(Message::Summoned).boxed(),
        None => stream::pending().boxed(),
    }
}

const SIZE: Size = Size::new(1180.0, 760.0);

/// En una pantalla donde no cabe, la ventana empieza maximizada en vez de salirse.
fn fit(id: window::Id) -> Task<Message> {
    window::monitor_size(id).then(move |screen| match screen {
        // El alto cuenta también la barra de título y la del sistema.
        Some(screen) if screen.width < SIZE.width || screen.height < SIZE.height + 90.0 => {
            window::maximize(id, true)
        }
        _ => Task::none(),
    })
}

fn boot(data: Option<PathBuf>, files: Vec<PathBuf>) -> (App, Task<Message>) {
    *REQUESTS.lock().expect("arranque") = Some(platform::requests());
    let (app, start) = App::new(data, files);
    let ready = window::latest().and_then(|id| {
        let scale = window::scale_factor(id).map(move |scale| Message::WindowReady(id, scale));
        Task::batch([scale, fit(id)])
    });
    let theme = system::theme().map(Message::SystemTheme);
    (app, Task::batch([ready, theme, start]))
}

fn subscription(_: &App) -> Subscription<Message> {
    Subscription::batch([
        events::listen(),
        system::theme_changes().map(Message::SystemTheme),
        Subscription::run(summons),
        Subscription::run(requests),
    ])
}

fn icon() -> Option<window::Icon> {
    const PIXELS: &[u8] = include_bytes!("../assets/icons/window-64.rgba");
    window::icon::from_rgba(PIXELS.to_vec(), 64, 64).ok()
}

fn main() -> iced::Result {
    let data = platform::data_dir();
    let cwd = platform::start_dir();
    let files = platform::files_from_args(std::env::args(), &cwd);
    if let Some(dir) = data.as_ref().filter(|d| std::fs::create_dir_all(d).is_ok()) {
        match claim(dir, &files) {
            Ok(Instance::Sent) => return Ok(()),
            Ok(Instance::First(waiting)) => *SUMMONS.lock().expect("arranque") = Some(waiting),
            // Sin canal entre instancias la app funciona igual.
            Err(_) => {}
        }
    }
    fonts::load();
    iced::application(
        move || boot(data.clone(), files.clone()),
        App::update,
        App::view,
    )
    .title(App::title)
    .subscription(subscription)
    .theme(|app: &App| match app.is_dark() {
        true => iced::Theme::Dark,
        false => iced::Theme::Light,
    })
    .style(App::style)
    .default_font(fonts::UI)
    .window(window::Settings {
        size: SIZE,
        min_size: Some(Size::new(460.0, 360.0)),
        position: window::Position::Centered,
        icon: icon(),
        exit_on_close_request: false,
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            // El nombre del archivo .desktop: así el escritorio le pone su icono.
            application_id: "lume-pad".into(),
            ..Default::default()
        },
        ..window::Settings::default()
    })
    .run()
}
