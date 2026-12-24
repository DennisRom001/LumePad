//! Búsqueda y reemplazo por bloques: no copia el documento entero para buscar.

use regex::{NoExpand, Regex, RegexBuilder};
use ropey::{Rope, RopeBuilder};
use std::{
    borrow::Cow,
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};

const BLOCK: usize = 1 << 20;

#[derive(Debug, Clone)]
pub struct Query {
    regex: Regex,
    literal: bool,
    /// Una expresión que puede abarcar varias líneas necesita ver el texto completo.
    whole: bool,
}

impl Query {
    /// `None` si está vacía o la expresión no es válida.
    pub fn new(text: &str, case_sensitive: bool, regexp: bool) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let pattern = match regexp {
            true => Cow::Borrowed(text),
            false => Cow::Owned(regex::escape(text)),
        };
        let regex = RegexBuilder::new(&pattern)
            .case_insensitive(!case_sensitive)
            .multi_line(true)
            .build()
            .ok()?;
        let whole = match regexp {
            true => ["\\", "[^", "(?"].iter().any(|s| text.contains(s)),
            false => text.contains('\n'),
        };
        Some(Self {
            regex,
            literal: !regexp,
            whole,
        })
    }
}

/// Recorre el texto en bloques que terminan en fin de línea. `f` devuelve si continuar.
fn blocks(rope: &Rope, start: usize, whole: bool, mut f: impl FnMut(usize, &str) -> bool) {
    let mut at = start;
    let mut block = String::new();
    for chunk in rope.slice(start..).chunks() {
        let mut rest = chunk;
        if !whole && block.len() + chunk.len() >= BLOCK {
            if let Some(i) = chunk.rfind('\n') {
                block.push_str(&chunk[..=i]);
                rest = &chunk[i + 1..];
                if !f(at, &block) {
                    return;
                }
                at += block.chars().count();
                block.clear();
            }
        }
        block.push_str(rest);
    }
    if !block.is_empty() || at == start {
        f(at, &block);
    }
}

/// Coincidencias (en caracteres) desde el inicio, hasta `limit`.
pub fn find_all(
    rope: &Rope,
    query: &Query,
    limit: usize,
    cancel: &AtomicBool,
) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    blocks(rope, 0, query.whole, |base, text| {
        let (mut byte, mut char) = (0, base);
        for m in query.regex.find_iter(text).filter(|m| !m.is_empty()) {
            char += text[byte..m.start()].chars().count();
            let end = char + m.as_str().chars().count();
            found.push(char..end);
            (byte, char) = (m.end(), end);
            if found.len() == limit {
                return false;
            }
        }
        !cancel.load(Ordering::Relaxed)
    });
    found
}

/// La siguiente coincidencia desde `from`, dando la vuelta al llegar al final.
pub fn find_next(rope: &Rope, query: &Query, from: usize) -> Option<Range<usize>> {
    let search = |start: usize, from: usize| {
        let mut hit = None;
        blocks(rope, start, query.whole, |base, text| {
            let skip = text
                .char_indices()
                .nth(from.saturating_sub(base))
                .map_or(text.len(), |(i, _)| i);
            // `find_at` respeta los límites de palabra y línea anteriores a `skip`.
            let mut at = skip;
            while let Some(m) = query.regex.find_at(text, at) {
                if !m.is_empty() {
                    let start = base + text[..m.start()].chars().count();
                    hit = Some(start..start + m.as_str().chars().count());
                    return false;
                }
                match text[m.end()..].chars().next() {
                    Some(c) => at = m.end() + c.len_utf8(),
                    None => break,
                }
            }
            true
        });
        hit
    };
    let from = from.min(rope.len_chars());
    let start = match query.whole {
        true => 0,
        false => rope.line_to_char(rope.char_to_line(from)),
    };
    search(start, from).or_else(|| search(0, 0))
}

/// La última coincidencia que termina antes de `before` o, si no hay, la última de todas.
pub fn find_prev(rope: &Rope, query: &Query, before: usize) -> Option<Range<usize>> {
    let all = find_all(rope, query, usize::MAX, &AtomicBool::new(false));
    let i = all.partition_point(|m| m.end <= before);
    all.get(i.checked_sub(1).unwrap_or(all.len().checked_sub(1)?))
        .cloned()
}

/// Documento con todos los reemplazos y cuántos fueron.
/// En expresiones regulares, `$1` y `$&` insertan lo capturado.
pub fn replace_all(rope: &Rope, query: &Query, with: &str) -> (Rope, usize) {
    let template = expand_template(with);
    let mut out = RopeBuilder::new();
    let mut count = 0;
    blocks(rope, 0, query.whole, |_, text| {
        count += query.regex.find_iter(text).count();
        let text = match query.literal {
            true => query.regex.replace_all(text, NoExpand(with)),
            false => query.regex.replace_all(text, template.as_str()),
        };
        out.append(&text);
        true
    });
    (out.finish(), count)
}

/// `$1a` significa «grupo 1 y una a», como en la versión anterior.
fn expand_template(with: &str) -> String {
    let mut out = String::new();
    let mut chars = with.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek().copied()) {
            ('$', Some('&')) => {
                chars.next();
                out.push_str("${0}");
            }
            ('$', Some('0'..='9')) => {
                out.push_str("${");
                while let Some(d) = chars.next_if(char::is_ascii_digit) {
                    out.push(d);
                }
                out.push('}');
            }
            ('$', next) => {
                out.push_str("$$");
                if next == Some('$') {
                    chars.next();
                }
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;

    fn all(text: &str, q: &Query) -> Vec<Range<usize>> {
        find_all(&text.into(), q, usize::MAX, &AtomicBool::new(false))
    }

    #[test]
    fn literal_case_and_regex() {
        let text = "Año a.o\naño";
        assert_eq!(
            all(text, &Query::new("AÑO", false, false).unwrap()),
            [0..3, 8..11]
        );
        assert_eq!(all(text, &Query::new("año", true, false).unwrap()), [8..11]);
        assert_eq!(all(text, &Query::new("a.o", true, false).unwrap()), [4..7]);
        assert_eq!(
            all(text, &Query::new("^a.o$", true, true).unwrap()),
            [8..11]
        );
        assert_eq!(
            all("a\nb", &Query::new("a\\sb", true, true).unwrap()),
            [0..3]
        );
        assert!(Query::new("(", true, true).is_none());
        assert!(all("abc", &Query::new("x*", true, true).unwrap()).is_empty());
    }

    #[test]
    fn matches_across_blocks_match_a_plain_search() {
        let mut text = String::new();
        while text.len() < BLOCK * 3 {
            text.push_str(&format!("línea {} aguja\n", text.len()));
        }
        let rope = Rope::from(text.as_str());
        let q = Query::new("aguja", true, false).unwrap();
        let found = find_all(&rope, &q, usize::MAX, &AtomicBool::new(false));
        assert_eq!(found.len(), text.matches("aguja").count());
        for r in found.iter().step_by(997) {
            assert_eq!(rope.slice(r.clone()), "aguja");
        }
        let last = found.last().unwrap().clone();
        assert_eq!(find_next(&rope, &q, last.start), Some(last.clone()));
        assert_eq!(find_next(&rope, &q, last.end), Some(found[0].clone()));
        let (out, n) = replace_all(&rope, &q, "$1");
        assert_eq!(n, found.len());
        assert!(out == text.replace("aguja", "$1").as_str());
    }

    #[test]
    fn replacement_groups() {
        let q = Query::new("(\\w+)@(\\w+)", true, true).unwrap();
        let (out, n) = replace_all(&"a@b c@d".into(), &q, "$2a-$& $x");
        assert_eq!((out.to_string().as_str(), n), ("ba-a@b $x da-c@d $x", 2));
    }
}
