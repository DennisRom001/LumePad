//! La app completa sin ventana: mensajes reales, archivos reales y tareas reales.

use super::*;
use crate::{core::settings, editor::buffer::Dir};
use iced::futures::{stream::BoxStream, StreamExt};
use iced_runtime::{task::into_stream, Action as Effect};
use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
    task::{Context, Poll, Wake},
    time::SystemTime,
};

#[derive(Default)]
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Relaxed);
    }
}

struct Bench {
    app: App,
    tasks: Vec<BoxStream<'static, Effect<Message>>>,
    exited: bool,
}

impl Bench {
    fn new(data: &Path, files: &[&Path]) -> Self {
        let files = files.iter().map(|p| p.to_path_buf()).collect();
        let (app, task) = App::new(Some(data.into()), files);
        let mut bench = Self {
            app,
            tasks: into_stream(task).into_iter().collect(),
            exited: false,
        };
        bench.pump();
        bench
    }

    /// Atiende todo lo que no dependa del reloj.
    fn pump(&mut self) {
        let woken = Arc::new(Woken::default());
        let waker = woken.clone().into();
        let mut context = Context::from_waker(&waker);
        let mut i = 0;
        while i < self.tasks.len() {
            match self.tasks[i].poll_next_unpin(&mut context) {
                Poll::Ready(Some(Effect::Output(message))) => {
                    let task = self.app.update(message);
                    self.tasks.extend(into_stream(task));
                    i = 0;
                }
                Poll::Ready(Some(Effect::Exit)) => self.exited = true,
                Poll::Ready(Some(_)) => {}
                Poll::Ready(None) => drop(self.tasks.remove(i)),
                // Una tarea puede ceder el turno y pedir que la vuelvan a atender.
                Poll::Pending if woken.0.swap(false, Ordering::Relaxed) => {}
                Poll::Pending => i += 1,
            }
        }
    }

    fn send(&mut self, message: Message) -> &mut Self {
        let task = self.app.update(message);
        self.tasks.extend(into_stream(task));
        self.pump();
        self
    }

    fn run(&mut self, command: Command) -> &mut Self {
        self.send(Message::Command(command))
    }

    fn write(&mut self, text: &str) -> &mut Self {
        self.send(Message::Edit(Action::Type(text.into())))
    }

    fn wait(&mut self, mut done: impl FnMut(&App) -> bool) {
        let limit = Instant::now() + Duration::from_secs(5);
        while !done(&self.app) {
            assert!(Instant::now() < limit, "no llegó a ocurrir");
            std::thread::sleep(Duration::from_millis(5));
            self.pump();
        }
    }

    fn text(&self) -> String {
        self.app
            .doc()
            .expect("sin texto")
            .buffer()
            .rope()
            .to_string()
    }

    fn titles(&self) -> Vec<&str> {
        self.app.tabs.iter().map(|t| t.title.as_str()).collect()
    }

    fn choice(&self) -> &Choice {
        match &self.app.modal {
            Some(Modal::Choice(choice)) => choice,
            _ => panic!("no hay pregunta"),
        }
    }

    fn answer(&mut self, label: &str) -> &mut Self {
        let found = self.choice().actions.iter().find(|a| a.label == label);
        let message = found.expect(label).message.clone();
        self.send(message)
    }

    /// Lo que haría el diálogo de «Guardar como».
    fn save_at(&mut self, path: &Path) -> &mut Self {
        let request = SaveRequest::new(self.app.active.clone());
        self.send(Message::Picked(request, Some(path.into())))
    }
}

fn modified(path: &Path) -> SystemTime {
    fs::metadata(path).unwrap().modified().unwrap()
}

fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn drafts_survive_closing_and_nothing_is_written_without_changes() {
    let dir = tempfile::tempdir().unwrap();
    let index = dir.path().join("session.json");
    let mut b = Bench::new(dir.path(), &[]);
    assert_eq!(b.titles(), ["Sin título 1"]);
    assert!(!index.exists());

    b.write("¡Hola, ñandú! 👍");
    b.run(Command::New).write("dos");
    assert!(b.app.title().starts_with("• Sin título 2"));
    b.wait(|a| a.autosave.due().is_none() && !a.writing);
    let (stamp, bytes) = (modified(&index), fs::read(&index).unwrap());

    // Mover el cursor, cambiar de pestaña, perder el foco o hacer zoom no toca la sesión.
    b.run(Command::Previous).run(Command::Next);
    b.send(Message::Edit(Action::Move(
        crate::editor::Motion::Char(Dir::Back),
        false,
    )));
    b.send(Message::Unfocused).run(Command::ZoomIn);
    assert!(b.app.autosave.due().is_none());
    std::thread::sleep(Duration::from_millis(900));
    b.pump();
    assert_eq!(
        (modified(&index), fs::read(&index).unwrap()),
        (stamp, bytes)
    );

    b.run(Command::Previous).send(Message::CloseWindow);
    assert!(b.exited);
    let mut b = Bench::new(dir.path(), &[]);
    assert_eq!(b.titles(), ["Sin título 1", "Sin título 2"]);
    assert_eq!(b.text(), "¡Hola, ñandú! 👍");
    assert!(b.app.tab().is_dirty());
    assert!(
        matches!(b.app.tabs[1].state, State::Idle),
        "solo se lee lo visible"
    );
    b.run(Command::Next);
    assert_eq!(b.text(), "dos");
    // El cursor vuelve a donde estaba.
    b.write("!");
    assert_eq!(b.text(), "do!s");
}

#[test]
fn open_edit_and_save_keep_encoding_and_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("viejo.txt");
    fs::write(&path, b"a\xF1o\r\nfin\r\n").unwrap();
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    assert_eq!(b.titles(), ["viejo.txt"], "la pestaña vacía se reemplaza");
    assert_eq!(b.text(), "año\nfin\n");
    b.write("¿").run(Command::Save);
    assert_eq!(fs::read(&path).unwrap(), b"\xBFa\xF1o\r\nfin\r\n");
    assert!(!b.app.tab().is_dirty());

    // Abrirlo otra vez solo lo muestra.
    b.run(Command::New).send(Message::Open(vec![path.clone()]));
    assert_eq!(b.titles(), ["viejo.txt", "Sin título 1"]);
    assert_eq!(b.app.tab().title, "viejo.txt");

    // Un carácter que no existe en Windows-1252 pide pasar a UTF-8.
    b.write("😀").run(Command::Save).answer("Guardar en UTF-8");
    assert_eq!(fs::read_to_string(&path).unwrap(), "¿😀año\r\nfin\r\n");
    b.run(Command::Eol).run(Command::Save);
    assert_eq!(fs::read_to_string(&path).unwrap(), "¿😀año\nfin\n");
}

#[test]
fn a_file_changed_by_another_program_is_not_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(dir.path(), "a.txt", "uno");
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    b.write("mío ");
    fs::write(&path, "cambio ajeno").unwrap();
    b.run(Command::Save);
    assert_eq!(b.choice().title, "a.txt cambió en disco");
    assert_eq!(fs::read_to_string(&path).unwrap(), "cambio ajeno");
    b.send(Message::Escape);
    assert!(b.app.modal.is_none() && b.app.tab().is_dirty());
    b.run(Command::Save).answer("Sobrescribir");
    assert_eq!(fs::read_to_string(&path).unwrap(), "mío uno");

    fs::write(&path, "de nuevo").unwrap();
    b.run(Command::Reload);
    assert_eq!(b.text(), "de nuevo");
    b.write("x").run(Command::Reload);
    // Recargar pierde lo escrito: Intro no debe aceptarlo sin querer.
    b.send(Message::Nav(Nav::Accept));
    assert!(b.app.modal.is_none() && b.app.tab().is_dirty());
    b.run(Command::Reload).answer("Recargar");
    assert_eq!(b.text(), "de nuevo");
}

#[test]
fn closing_a_changed_tab_asks_first() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(dir.path(), "a.md", "uno");
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    b.write("x").run(Command::Close);
    assert_eq!(b.choice().title, "¿Guardar a.md?");
    // Los atajos no atraviesan el diálogo.
    b.run(Command::New);
    assert_eq!(b.titles(), ["a.md"]);
    b.send(Message::CloseModal);
    assert_eq!(b.text(), "xuno");
    b.run(Command::Close).answer("Guardar");
    assert_eq!(fs::read_to_string(&path).unwrap(), "xuno");
    assert_eq!(b.titles(), ["Sin título 1"], "nunca queda sin pestañas");

    b.write("borrador").run(Command::Close).answer("No guardar");
    assert_eq!(
        (b.titles(), b.text()),
        (vec!["Sin título 1"], String::new())
    );
}

#[test]
fn saving_a_new_tab_detects_its_type_and_replaces_its_twin() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(dir.path(), "datos.json", "{}");
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    b.run(Command::New).write("{\"a\":[1,2]}");
    b.save_at(&path);
    assert_eq!(b.titles(), ["datos.json"]);
    assert_eq!(b.app.tab().lang.id, "json");
    b.run(Command::FormatJson);
    assert_eq!(b.text(), "{\n  \"a\": [\n    1,\n    2\n  ]\n}");
    b.send(Message::Edit(Action::Undo));
    assert_eq!(b.text(), "{\"a\":[1,2]}");
    assert!(!b.app.tab().is_dirty(), "deshacer vuelve a lo guardado");
    b.write(",").run(Command::FormatJson);
    assert!(b.app.toast.as_ref().is_some_and(|t| t.error));
}

#[test]
fn mixed_line_endings_ask_before_changing_them() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(dir.path(), "m.txt", "a\r\nb\r\nc\n");
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    b.write("x").run(Command::Save);
    assert_eq!(fs::read_to_string(&path).unwrap(), "a\r\nb\r\nc\n");
    b.send(Message::Nav(Nav::Accept));
    assert_eq!(fs::read_to_string(&path).unwrap(), "xa\r\nb\r\nc\r\n");
}

#[test]
fn find_and_replace() {
    let dir = tempfile::tempdir().unwrap();
    let path = file(dir.path(), "a.txt", "uno dos UNO dos uno");
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    b.run(Command::Find).send(Message::FindText("uno".into()));
    assert_eq!(b.app.find_status(), ("3".into(), false));
    b.send(Message::FindGo(find::Go::Next));
    assert_eq!(b.app.find_status().0, "1 de 3");
    b.send(Message::FindGo(find::Go::Previous));
    assert_eq!(b.app.find_status().0, "3 de 3");
    b.send(Message::FindCase);
    assert_eq!(b.app.find_status().0, "2 de 2");
    b.send(Message::FindText("nada".into()));
    assert_eq!(b.app.find_status(), ("Sin resultados".into(), true));
    b.send(Message::FindRegex)
        .send(Message::FindText("(".into()));
    assert_eq!(b.app.find_status(), ("Regex no válida".into(), true));

    b.send(Message::FindText("^(uno) (d)".into()));
    b.send(Message::ReplaceText("$2-$1 ".into()));
    b.send(Message::FindGo(find::Go::Next))
        .send(Message::Replace);
    assert_eq!(b.text(), "d-uno os UNO dos uno");
    b.send(Message::FindRegex).send(Message::FindCase);
    b.send(Message::FindText("uno".into()));
    b.send(Message::ReplaceText("$1".into()))
        .send(Message::ReplaceAll);
    assert_eq!(b.text(), "d-$1 os $1 dos $1");
    b.send(Message::Edit(Action::Undo));
    assert_eq!(b.text(), "d-uno os UNO dos uno");
    b.send(Message::Escape);
    assert!(b.app.find.is_none() && b.app.doc().unwrap().matches().is_empty());
}

#[test]
fn palette_filters_and_runs() {
    let dir = tempfile::tempdir().unwrap();
    let mut b = Bench::new(dir.path(), &[]);
    b.run(Command::Palette);
    b.send(Message::PaletteText("pestana izq".into()));
    let labels: Vec<_> = b.app.palette_items().into_iter().map(|i| i.label).collect();
    assert_eq!(labels, ["Pestañas: izquierda"]);
    b.send(Message::PaletteSubmit);
    assert!(b.app.modal.is_none());
    let saved = Settings::load(&dir.path().join("settings.json"));
    assert_eq!(saved.dock, settings::Dock::Left);

    b.run(Command::Settings);
    b.send(Message::Adjust(Command::Theme(settings::Theme::Dark)));
    assert!(b.app.is_dark() && b.app.modal.is_some());
    assert!(Bench::new(dir.path(), &[]).app.is_dark());
}

#[test]
fn problems_are_explained_and_lose_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("datos");
    let path = file(dir.path(), "a.txt", "uno");
    let mut b = Bench::new(&data, &[&path]);
    b.send(Message::Open(vec![dir.path().join("no-existe.txt")]));
    let toast = &b.app.toast.as_ref().unwrap().text;
    assert_eq!(toast, "no-existe.txt: No se encontró el archivo");
    b.send(Message::CloseWindow);

    fs::remove_file(&path).unwrap();
    let mut b = Bench::new(&data, &[]);
    assert!(matches!(b.app.tab().state, State::Failed(_)));
    fs::write(&path, "volvió").unwrap();
    let id = b.app.active.clone();
    b.send(Message::Retry(id));
    assert_eq!(b.text(), "volvió");

    // Sin poder guardar borradores, cerrar con cambios pregunta.
    b.write("x");
    b.app.store = None;
    b.send(Message::CloseWindow);
    assert_eq!(b.choice().title, "¿Cerrar y perder los cambios?");
    assert!(!b.exited);
    b.answer("Cerrar sin guardar");
    assert!(b.exited);
}

#[test]
fn updates_never_interrupt_or_lose_work() {
    use update::{Event, Phase};
    let dir = tempfile::tempdir().unwrap();
    let mut b = Bench::new(dir.path(), &[]);
    let send = |b: &mut Bench, event| {
        b.send(Message::Update(event));
    };
    let failed = |silent| Event::Checked {
        silent,
        result: Err("sin red".into()),
    };
    // Al abrir, un fallo no molesta; si lo pidió el usuario, sí se explica.
    send(&mut b, failed(true));
    assert_eq!(b.app.update_status(), (String::new(), false));
    send(&mut b, failed(false));
    assert_eq!(b.app.update_status(), ("sin red".into(), true));
    let result = Ok(None);
    send(
        &mut b,
        Event::Checked {
            silent: false,
            result,
        },
    );
    assert_eq!(b.app.update_status().0, "Estás en la última versión");

    let found: crate::platform::update::Update = found_update();
    let result = Ok(Some(Box::new(found)));
    send(
        &mut b,
        Event::Checked {
            silent: true,
            result,
        },
    );
    assert_eq!(b.app.update_status().0, "Nueva versión disponible: v9.9.9");
    send(&mut b, Event::Progress(40));
    assert_eq!(b.app.update_status().0, "Descargando… 40 %");
    assert!(b.app.updates.busy());

    // Sin poder guardar los borradores no se instala.
    b.write("importante");
    b.app.store = None;
    send(&mut b, Event::Downloaded(Ok(Arc::new(Vec::new()))));
    assert!(matches!(b.app.updates.phase, Phase::Failed(_)));
    assert!(b
        .app
        .update_status()
        .0
        .starts_with("No se pudieron guardar"));
    assert!(!b.exited && b.app.updates.found.is_some());
    assert_eq!(b.text(), "importante");
}

/// Pulsa en un punto de la ventana, como el ratón, y entrega lo que emita la interfaz.
fn click(b: &mut Bench, x: f32, y: f32) {
    use iced::advanced::{clipboard, mouse, renderer::Headless};
    use iced_runtime::{user_interface::Cache, UserInterface};
    let size = b.app.size;
    let mut renderer: iced::Renderer = iced::futures::executor::block_on(
        <iced::Renderer as Headless>::new(crate::ui::fonts::UI, 16.0.into(), None),
    )
    .unwrap();
    let mut messages = Vec::new();
    let mut ui = UserInterface::build(b.app.view(), size, Cache::new(), &mut renderer);
    let position = iced::Point::new(x, y);
    let events = [
        mouse::Event::CursorMoved { position },
        mouse::Event::ButtonPressed(mouse::Button::Left),
        mouse::Event::ButtonReleased(mouse::Button::Left),
    ]
    .map(iced::Event::Mouse);
    let cursor = mouse::Cursor::Available(position);
    let _ = ui.update(
        &events,
        cursor,
        &mut renderer,
        &mut clipboard::Null,
        &mut messages,
    );
    drop(ui);
    for message in messages {
        b.send(message);
    }
}

#[test]
fn the_mouse_reaches_every_layer() {
    crate::ui::fonts::load();
    let dir = tempfile::tempdir().unwrap();
    let mut b = Bench::new(dir.path(), &[]);
    let result = Ok(Some(Box::new(found_update())));
    b.send(Message::Update(update::Event::Checked {
        silent: true,
        result,
    }));
    // «Actualizar a v9.9.9», en la barra de estado.
    click(&mut b, 990.0, 744.0);
    assert!(matches!(b.app.modal, Some(Modal::Settings)));
    // Fuera del panel se cierra; dentro, no.
    click(&mut b, 590.0, 60.0 + 300.0);
    assert!(b.app.modal.is_some());
    click(&mut b, 20.0, 400.0);
    assert!(b.app.modal.is_none());
    // El botón de nueva pestaña.
    let tabs = b.app.tabs.len();
    click(&mut b, 643.0, 40.0);
    assert_eq!(b.app.tabs.len(), tabs + 1);
    // Un clic en el texto mueve el cursor.
    b.write("hola");
    click(&mut b, 72.0, 168.0);
    b.write("¡");
    assert_eq!(b.text(), "¡hola");
}

/// La ventana solo repinta lo que cambia. Tras cada paso tiene que quedar igual que si se
/// hubiera dibujado entera.
#[test]
fn partial_repaints_leave_no_traces() {
    use iced::advanced::{mouse, renderer::Headless, renderer::Style};
    use iced_runtime::{user_interface::Cache, UserInterface};
    use iced_tiny_skia::{
        graphics::{damage, Viewport},
        Layer, Renderer,
    };
    crate::ui::fonts::load();
    let dir = tempfile::tempdir().unwrap();
    let text = file(dir.path(), "notas.txt", "uno\ndos ñandú\ntres\n");
    let json = file(dir.path(), "datos.json", "{\"a\": [1, 2]}\n");
    let mut b = Bench::new(&dir.path().join("datos"), &[&text, &json]);
    let size = Size::new(900.0, 600.0);
    b.app.size = size;

    let mut renderer: Renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(
        crate::ui::fonts::UI,
        16.0.into(),
        None,
    ))
    .unwrap();
    let viewport = Viewport::with_physical_size(Size::new(900, 600), 1.0);
    let whole = [iced::Rectangle::with_size(size)];
    let mut mask = tiny_skia::Mask::new(900, 600).unwrap();
    let mut seen = tiny_skia::Pixmap::new(900, 600).unwrap();
    // Como la app: lo que no cambia conserva su texto ya calculado.
    let mut cache = Cache::new();
    let mut before: Option<(Vec<Layer>, iced::Color)> = None;

    let mut step = |b: &mut Bench, name: &str| {
        let style = b.app.style(&iced::Theme::Light);
        let mut ui = UserInterface::build(
            b.app.view(),
            size,
            std::mem::take(&mut cache),
            &mut renderer,
        );
        let text = Style {
            text_color: style.text_color,
        };
        let cursor = mouse::Cursor::Unavailable;
        ui.draw(&mut renderer, &iced::Theme::Light, &text, cursor);
        let background = style.background_color;
        let layers = renderer.layers().to_vec();
        let changed = match &before {
            Some((old, color)) if *color == background => {
                let changed = damage::diff(old, &layers, |l| vec![l.bounds], Layer::damage);
                damage::group(changed, whole[0])
            }
            _ => whole.to_vec(),
        };
        if !changed.is_empty() {
            let mut pixels = seen.as_mut();
            renderer.draw(&mut pixels, &mut mask, &viewport, &changed, background);
        }
        let mut full = tiny_skia::Pixmap::new(900, 600).unwrap();
        renderer.draw(&mut full.as_mut(), &mut mask, &viewport, &whole, background);
        // Un borde suavizado puede variar un poco al recortarlo; un resto de texto, mucho.
        let far = |(a, b): &(&u8, &u8)| a.abs_diff(**b) > 48;
        let wrong: Vec<_> = (seen.data().iter().zip(full.data()).enumerate())
            .filter(|(_, pair)| far(pair))
            .map(|(i, _)| (i / 4 % 900, i / 4 / 900))
            .collect();
        assert!(
            wrong.is_empty(),
            "{name}: {} restos, desde {:?} hasta {:?}",
            wrong.len(),
            wrong.first(),
            wrong.last()
        );
        cache = ui.into_cache();
        before = Some((layers, background));
    };

    step(&mut b, "inicio");
    b.run(Command::Previous);
    step(&mut b, "cambiar de pestaña");
    for lang in ["markdown", "text", "markdown", "json", "text"] {
        let lang = crate::core::lang::LANGUAGES.iter().find(|l| l.id == lang);
        b.send(Message::Language(lang.unwrap()));
        step(&mut b, "cambiar de lenguaje");
    }
    b.write("hola ");
    step(&mut b, "escribir");
    b.write("\n\n");
    step(&mut b, "líneas nuevas");
    b.run(Command::Find);
    step(&mut b, "abrir la búsqueda");
    b.send(Message::FindText("dos".into()));
    step(&mut b, "buscar");
    b.send(Message::Escape);
    step(&mut b, "cerrar la búsqueda");
    b.run(Command::Settings);
    step(&mut b, "ajustes");
    b.send(Message::Adjust(Command::Theme(Theme::Dark)));
    step(&mut b, "tema");
    b.send(Message::Adjust(Command::Dock(settings::Dock::Left)));
    step(&mut b, "barra a la izquierda");
    b.send(Message::Escape);
    step(&mut b, "cerrar ajustes");
    b.run(Command::Palette);
    step(&mut b, "paleta");
    b.send(Message::Escape);
    b.run(Command::New);
    step(&mut b, "pestaña nueva");
    b.run(Command::Close);
    step(&mut b, "cerrar pestaña");
}

fn found_update() -> crate::platform::update::Update {
    use cargo_packager_updater::{http::HeaderMap, Config, Update, UpdateFormat};
    Update {
        config: Config::default(),
        body: None,
        current_version: "0.2.0".into(),
        version: "9.9.9".into(),
        date: None,
        target: "windows-x86_64-nsis".into(),
        extract_path: PathBuf::new(),
        download_url: "http://127.0.0.1:9/x".parse().unwrap(),
        signature: String::new(),
        timeout: None,
        headers: HeaderMap::new(),
        format: UpdateFormat::Nsis,
    }
}

/// Dibuja la app en varios estados en la carpeta `LUMEPAD_SHOTS`, como RGBA sin comprimir.
#[test]
#[ignore = "genera capturas para revisarlas a ojo"]
fn screenshots() {
    use iced::advanced::{mouse, renderer::Headless, renderer::Style};
    use iced_runtime::{user_interface::Cache, UserInterface};
    crate::ui::fonts::load();
    let out = PathBuf::from(std::env::var("LUMEPAD_SHOTS").expect("LUMEPAD_SHOTS"));
    let shot = |b: &mut Bench, name: &str, size: Size, scale: f32| {
        b.app.size = size;
        b.send(Message::Rescaled(scale));
        let mut renderer: iced::Renderer = iced::futures::executor::block_on(
            <iced::Renderer as Headless>::new(crate::ui::fonts::UI, 16.0.into(), None),
        )
        .unwrap();
        let style = b.app.style(&iced::Theme::Light);
        let mut ui = UserInterface::build(b.app.view(), size, Cache::new(), &mut renderer);
        let text = Style {
            text_color: style.text_color,
        };
        ui.draw(
            &mut renderer,
            &iced::Theme::Light,
            &text,
            mouse::Cursor::Unavailable,
        );
        let pixels = Size::new((size.width * scale) as u32, (size.height * scale) as u32);
        let bytes = renderer.screenshot(pixels, scale, style.background_color);
        let name = format!("{name}.{}x{}.rgba", pixels.width, pixels.height);
        fs::write(out.join(name), bytes).unwrap();
    };
    let dir = tempfile::tempdir().unwrap();
    let note = "# Reunión del martes\n¿Qué falta? ¡Añadir la señal! 25 °C, 3 × 4 = 12 €\nCon **negrita** y emojis ❤️ ⚠️ 👍 🎉 y el signo ❤ sin color\n\n- [enlace](https://ejemplo.ec)\n";
    let paths = [
        file(dir.path(), "reunión.md", note),
        file(
            dir.path(),
            "datos.json",
            "{\n  \"nombre\": \"ñandú\",\n  \"n\": [1, 2, true]\n}\n",
        ),
        file(
            dir.path(),
            "main.rs",
            "fn main() {\n    // hola\n    println!(\"¡Hola, {}!\", 42);\n}\n",
        ),
        file(
            dir.path(),
            "servidor.log",
            "2026-12-24 ERROR sin conexión\n",
        ),
        file(
            dir.path(),
            "un nombre larguísimo que no cabe en la pestaña.txt",
            "a",
        ),
    ];
    let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let mut b = Bench::new(&dir.path().join("datos"), &paths);
    let wide = Size::new(1180.0, 760.0);
    let id = b.app.tabs[0].id.clone();
    b.send(Message::Activate(id));
    shot(&mut b, "claro", wide, 1.0);
    b.write("x").run(Command::Replace);
    b.send(Message::FindText("e".into()));
    b.send(Message::FindGo(find::Go::Next));
    b.send(Message::Open(vec!["no-existe.txt".into()]));
    shot(&mut b, "buscar", wide, 1.0);
    b.send(Message::Escape).run(Command::Settings);
    shot(&mut b, "ajustes", wide, 1.0);
    b.send(Message::Adjust(Command::Theme(Theme::Dark)));
    b.send(Message::Adjust(Command::Dock(settings::Dock::Left)));
    b.send(Message::Escape).run(Command::Next);
    shot(&mut b, "oscuro", wide, 1.25);
    b.run(Command::Previous).run(Command::Close);
    shot(&mut b, "pregunta", wide, 1.0);
    b.send(Message::Escape);
    b.run(Command::Dock(settings::Dock::Bottom))
        .run(Command::Palette);
    shot(&mut b, "paleta", Size::new(900.0, 640.0), 1.0);
    b.send(Message::Escape).run(Command::Theme(Theme::Light));
    b.send(Message::Dragging(true));
    shot(&mut b, "soltar", Size::new(460.0, 360.0), 1.0);
    b.send(Message::Dragging(false));
    b.run(Command::Dock(settings::Dock::Right));
    shot(&mut b, "derecha", Size::new(700.0, 420.0), 1.0);
    b.run(Command::Dock(settings::Dock::Top));
    shot(&mut b, "minimo", Size::new(460.0, 360.0), 1.0);
    b.app.updates.found = Some(Box::new(found_update()));
    b.run(Command::Settings);
    shot(&mut b, "actualizar", wide, 1.0);
    shot(&mut b, "actualizar-minimo", Size::new(460.0, 360.0), 1.0);
    b.send(Message::Adjust(Command::Theme(Theme::Dark)));
    b.send(Message::Update(update::Event::Progress(40)));
    shot(&mut b, "descargando", wide, 1.0);
}

/// Coste de repintar la ventana entera, el peor caso, con un archivo de 100 MB.
#[test]
#[ignore = "mide tiempos"]
fn full_window_repaint() {
    use iced::advanced::{mouse, renderer::Headless, renderer::Style};
    use iced_runtime::{user_interface::Cache, UserInterface};
    crate::ui::fonts::load();
    let dir = tempfile::tempdir().unwrap();
    let line = "    let señal = procesar(\"texto de prueba\", 1234); // comentario\n";
    let path = file(
        dir.path(),
        "grande.rs",
        &line.repeat(100_000_000 / line.len()),
    );
    let mut b = Bench::new(&dir.path().join("datos"), &[&path]);
    for (w, h, scale) in [
        (1180.0, 760.0, 1.0),
        (1920.0, 1080.0, 1.0),
        (1920.0, 1080.0, 2.0),
    ] {
        let size = Size::new(w, h);
        b.app.size = size;
        b.send(Message::Rescaled(scale));
        let mut renderer: iced::Renderer = iced::futures::executor::block_on(
            <iced::Renderer as Headless>::new(crate::ui::fonts::UI, 16.0.into(), None),
        )
        .unwrap();
        let mut cache = Cache::new();
        let mut times = Vec::new();
        for i in 0..60 {
            let start = Instant::now();
            b.write(if i % 9 == 8 { "\n" } else { "a" });
            let style = b.app.style(&iced::Theme::Light);
            let mut ui = UserInterface::build(b.app.view(), size, cache, &mut renderer);
            let text = Style {
                text_color: style.text_color,
            };
            ui.draw(
                &mut renderer,
                &iced::Theme::Light,
                &text,
                mouse::Cursor::Unavailable,
            );
            cache = ui.into_cache();
            let pixels = Size::new((w * scale) as u32, (h * scale) as u32);
            renderer.screenshot(pixels, scale, style.background_color);
            times.push(start.elapsed().as_secs_f64() * 1e3);
        }
        times.sort_by(f64::total_cmp);
        println!(
            "REPINTAR {w}x{h}@{scale}: mediana {:.1} ms, p95 {:.1} ms",
            times[30], times[57]
        );
    }
}
