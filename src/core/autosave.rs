//! Cuándo guardar la sesión: tras una pausa, y solo si algo cambió.

use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

const DELAY: Duration = Duration::from_millis(800);
const DELAY_LARGE: Duration = Duration::from_secs(4);

#[derive(Debug, Default)]
pub struct Autosave {
    drafts: BTreeSet<String>,
    due: Option<Instant>,
}

impl Autosave {
    /// Cambió el texto de una pestaña.
    pub fn text_changed(&mut self, id: &str, large: bool, now: Instant) {
        self.drafts.insert(id.to_owned());
        self.due = Some(now + if large { DELAY_LARGE } else { DELAY });
    }

    /// Cambió otra cosa: pestañas, orden o cursor.
    pub fn layout_changed(&mut self, now: Instant) {
        self.due = self.due.max(Some(now + DELAY));
    }

    /// Cuándo hay que volver a mirar. Sin cambios no hay ningún temporizador.
    pub fn due(&self) -> Option<Instant> {
        self.due
    }

    /// Borradores por escribir si hay algo pendiente. Con `force` no espera (al cerrar).
    pub fn take(&mut self, now: Instant, force: bool) -> Option<BTreeSet<String>> {
        let due = self.due?;
        if !force && now < due {
            return None;
        }
        self.due = None;
        Some(std::mem::take(&mut self.drafts))
    }

    /// La escritura falló: se reintenta más tarde.
    pub fn retry(&mut self, drafts: BTreeSet<String>, now: Instant) {
        self.drafts.extend(drafts);
        self.due = Some(now + DELAY_LARGE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_a_pause_and_then_rests() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut a = Autosave::default();
        assert_eq!(a.take(t, true), None);
        a.text_changed("a", false, t);
        a.text_changed("a", false, ms(500));
        assert_eq!(a.take(ms(900), false), None);
        assert_eq!(a.take(ms(1300), false), Some(BTreeSet::from(["a".into()])));
        assert_eq!(a.due(), None);
        assert_eq!(a.take(ms(9000), true), None);
    }

    #[test]
    fn moving_the_cursor_does_not_shorten_the_wait_for_large_files() {
        let t = Instant::now();
        let mut a = Autosave::default();
        a.text_changed("a", true, t);
        a.layout_changed(t);
        assert_eq!(a.due(), Some(t + DELAY_LARGE));
    }
}
