//! Banco de pruebas del editor, sin el resto de la app.
//!
//! `cargo run --release --example editor_lab -- archivo.txt`
//! Con `--bench` recorre el archivo solo y escribe los tiempos por fotograma.

use iced::{
    advanced::widget::{operate, operation::focusable, Id},
    widget::{center, column, container, text},
    window, Element, Fill, Subscription, Task, Theme,
};
use lume_pad::{
    core::{error::Error, files, lang},
    editor::buffer::Dir,
    editor::{editor, search, theme, Action, Document, Motion},
    ui::fonts,
};
use std::{
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

#[derive(Debug, Clone)]
enum Message {
    Loaded(Result<(files::FileInfo, ropey::Rope), String>),
    Edit(Action),
    Scale(f32),
    Ignore,
    Frame(Instant),
    Resized(iced::Size),
    Found(usize, Duration),
    Replaced(ropey::Rope, usize, Duration),
    Saved(Duration),
}

struct Lab {
    scale: f32,
    started: Instant,
    doc: Option<Document>,
    status: String,
    bench: Option<Bench>,
}

#[derive(Default)]
struct Bench {
    phase: usize,
    step: usize,
    last: Option<Instant>,
    frames: Vec<f32>,
    waiting: bool,
}

const ID: &str = "editor";
const PHASES: [(&str, usize); 9] = [
    ("Cargando (la ventana sigue viva)", usize::MAX),
    ("Rueda del ratón", 240),
    ("Saltos con la barra", 120),
    ("Escribir en la mitad", 200),
    ("Intro y borrar al inicio", 100),
    ("Página arriba desde el final", 120),
    ("Seleccionar todo y bajar", 60),
    ("Mientras busca y reemplaza en segundo plano", usize::MAX),
    ("Deshacer todo y rehacer", 60),
];

fn args() -> (Option<PathBuf>, bool, bool) {
    let has = |flag| std::env::args().any(|a| a == flag);
    let file = std::env::args().skip(1).find(|a| !a.starts_with("--"));
    (
        file.map(PathBuf::from),
        has("--bench"),
        std::env::var_os("LAB_4K").is_some(),
    )
}

fn boot() -> (Lab, Task<Message>) {
    let (path, bench, _) = args();
    let lab = Lab {
        started: Instant::now(),
        doc: path
            .is_none()
            .then(|| Document::new("".into(), false, lang::by_id("text"), theme::LIGHT)),
        status: "Cargando…".into(),
        bench: bench.then(Bench::default),
        scale: 1.0,
    };
    let load = path.map(|p| {
        let read = async move { files::read(&p).map_err(|e: Error| e.to_string()) };
        Task::perform(read, Message::Loaded)
    });
    let scale = window::latest()
        .and_then(window::scale_factor)
        .map(Message::Scale);
    (lab, Task::batch([scale, load.unwrap_or_else(focus)]))
}

fn focus() -> Task<Message> {
    operate(focusable::focus(Id::new(ID)))
}

fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let t = Instant::now();
    let out = f();
    (out, t.elapsed())
}

impl Lab {
    fn rescale(&mut self) {
        if let Some(doc) = &mut self.doc {
            doc.set_scale(self.scale);
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(Ok((info, rope))) => {
                println!(
                    "Abierto en {} ms: {} líneas, {} MB",
                    self.started.elapsed().as_millis(),
                    rope.len_lines(),
                    info.size / 1_000_000
                );
                self.status = info.name.clone();
                self.doc = Some(Document::new(
                    rope,
                    true,
                    lang::detect(&info.name),
                    theme::LIGHT,
                ));
                self.rescale();
                if let Some(b) = &mut self.bench {
                    b.finish();
                }
                return focus();
            }
            Message::Loaded(Err(e)) => self.status = e,
            Message::Scale(scale) => {
                self.scale = scale;
                self.rescale();
            }
            Message::Ignore => {}
            Message::Edit(action) => {
                if let Some(doc) = &mut self.doc {
                    doc.perform(action);
                }
            }
            Message::Resized(size) => {
                println!("Ventana: {} x {}", size.width, size.height);
            }
            Message::Frame(now) => return self.frame(now),
            Message::Found(n, t) => {
                println!(
                    "  Buscar en todo el archivo: {} ms ({n} resultados)",
                    t.as_millis()
                );
                let rope = self.doc.as_ref().unwrap().buffer().rope().clone();
                return Task::perform(
                    async move {
                        let q = search::Query::new("texto", true, false).unwrap();
                        timed(|| search::replace_all(&rope, &q, "prosa"))
                    },
                    |((rope, n), t)| Message::Replaced(rope, n, t),
                );
            }
            Message::Replaced(rope, n, t) => {
                println!("  Reemplazar todo: {} ms ({n} cambios)", t.as_millis());
                let doc = self.doc.as_mut().unwrap();
                let ((), t) = timed(|| doc.replace_all(rope));
                println!(
                    "  Aplicarlo en la ventana: {:.1} ms",
                    t.as_secs_f32() * 1000.0
                );
                let rope = doc.buffer().rope().clone();
                return Task::perform(
                    async move {
                        let path = std::env::temp_dir().join("lumepad-lab.tmp");
                        let header = files::SaveHeader {
                            path: path.to_string_lossy().into_owned(),
                            encoding: files::Encoding::Utf8,
                            eol: files::Eol::Crlf,
                            expected_stamp: None,
                        };
                        let (saved, t) = timed(|| files::write(&header, &rope));
                        let _ = std::fs::remove_file(path);
                        saved.expect("guardar");
                        t
                    },
                    Message::Saved,
                );
            }
            Message::Saved(t) => {
                println!("  Guardar: {} ms", t.as_millis());
                self.bench.as_mut().unwrap().finish();
            }
        }
        Task::none()
    }

    fn frame(&mut self, now: Instant) -> Task<Message> {
        let Some(b) = &mut self.bench else {
            return Task::none();
        };
        if let Some(last) = b.last.replace(now) {
            b.frames.push((now - last).as_secs_f32() * 1000.0);
        }
        let Some(doc) = &mut self.doc else {
            return Task::none();
        };
        let step = b.step;
        b.step += 1;
        if step >= PHASES[b.phase].1 {
            b.finish();
            if b.phase == PHASES.len() {
                self.bench = None;
                println!("Fin");
            }
            return Task::none();
        }
        let edges = [Dir::Forward, Dir::Back];
        match b.phase {
            1 => drop(doc.perform(Action::Scroll(0.0, 69.0))),
            2 => drop(doc.perform(Action::ScrollTo((step * 37 % 120) as f64 / 120.0))),
            3 => {
                if step == 0 {
                    let middle = doc.buffer().rope().len_chars() / 2;
                    doc.select(middle..middle);
                }
                doc.perform(Action::Type("a".into()));
            }
            4 => {
                if step == 0 {
                    doc.perform(Action::Move(Motion::Document(Dir::Back), false));
                }
                doc.perform(if step.is_multiple_of(2) {
                    Action::Newline
                } else {
                    Action::Delete(Dir::Back, false)
                });
            }
            5 => {
                let motion = if step == 0 {
                    Motion::Document(Dir::Forward)
                } else {
                    Motion::Page(Dir::Back)
                };
                doc.perform(Action::Move(motion, false));
            }
            6 => {
                if step == 0 {
                    doc.perform(Action::SelectAll);
                }
                doc.perform(Action::Scroll(0.0, -69.0));
            }
            7 if !b.waiting => {
                b.waiting = true;
                let rope = doc.buffer().rope().clone();
                return Task::perform(
                    async move {
                        let q = search::Query::new("texto", false, false).unwrap();
                        timed(|| {
                            search::find_all(&rope, &q, usize::MAX, &AtomicBool::new(false)).len()
                        })
                    },
                    |(n, t)| Message::Found(n, t),
                );
            }
            8 => {
                doc.perform(if step < 30 {
                    Action::Undo
                } else {
                    Action::Redo
                });
                doc.perform(Action::Move(Motion::Document(edges[step % 2]), false));
            }
            _ => {}
        }
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let Some(doc) = &self.doc else {
            return center(text(&self.status)).into();
        };
        let (line, column) = doc.buffer().position();
        let modified = if doc.buffer().is_modified() {
            " · sin guardar"
        } else {
            ""
        };
        column![
            container(editor(doc, Id::new(ID), Message::Edit)).height(Fill),
            container(
                text(format!(
                    "{}   Ln {line}, Col {column}{modified}",
                    self.status
                ))
                .size(12)
            )
            .padding(6),
        ]
        .into()
    }

    fn subscription(&self) -> Subscription<Message> {
        match self.bench {
            Some(_) => Subscription::batch([
                window::frames().map(Message::Frame),
                window::resize_events().map(|(_, size)| Message::Resized(size)),
            ]),
            None => window::events().map(|(_, event)| match event {
                window::Event::Rescaled(scale) => Message::Scale(scale),
                _ => Message::Ignore,
            }),
        }
    }
}

impl Bench {
    fn finish(&mut self) {
        let mut f = std::mem::take(&mut self.frames);
        f.sort_by(f32::total_cmp);
        if let Some(max) = f.last() {
            let at = |p: f32| f[((f.len() - 1) as f32 * p) as usize];
            println!(
                "{}: mediana {:.1} ms, p95 {:.1} ms, máximo {:.1} ms ({} fotogramas)",
                PHASES[self.phase].0,
                at(0.5),
                at(0.95),
                max,
                f.len()
            );
        }
        *self = Bench {
            phase: self.phase + 1,
            last: None,
            ..Bench::default()
        };
    }
}

fn main() -> iced::Result {
    let size = if args().2 {
        (3072.0, 1728.0)
    } else {
        (1180.0, 760.0)
    };
    fonts::load();
    iced::application(boot, Lab::update, Lab::view)
        .subscription(Lab::subscription)
        .default_font(fonts::UI)
        .theme(|_: &Lab| Theme::Light)
        .style(|_, _| iced::theme::Style {
            background_color: theme::LIGHT.background,
            text_color: theme::LIGHT.text,
        })
        .title("Lume Pad · prueba del editor")
        .window_size(size)
        .run()
}
