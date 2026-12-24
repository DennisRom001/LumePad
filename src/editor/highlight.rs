//! Resaltado línea a línea: solo se calcula para lo visible.
//! Los comentarios y cadenas de varias líneas se colorean solo donde empiezan.

use crate::core::lang::{Family, Lang};
use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Keyword,
    Control,
    String,
    Number,
    Function,
    Property,
    Comment,
    Heading,
    Strong,
    Danger,
}

type Span = (Range<usize>, Kind);

const CONTROL: &[&str] = &[
    "if", "else", "elif", "for", "while", "loop", "match", "switch", "case", "return", "break",
    "continue", "import", "from", "export", "use", "mod", "try", "catch", "except", "finally",
    "throw", "raise", "await", "yield", "with", "then", "fi", "do", "done", "esac", "in",
];

fn keywords(lang: &str) -> &'static [&'static str] {
    match lang {
        "javascript" | "typescript" => &[
            "const",
            "let",
            "var",
            "function",
            "class",
            "extends",
            "new",
            "this",
            "super",
            "typeof",
            "instanceof",
            "async",
            "static",
            "get",
            "set",
            "of",
            "void",
            "delete",
            "null",
            "undefined",
            "true",
            "false",
            "interface",
            "type",
            "enum",
            "implements",
            "private",
            "public",
            "protected",
            "readonly",
            "as",
            "declare",
            "namespace",
            "string",
            "number",
            "boolean",
            "any",
            "default",
        ],
        "python" => &[
            "def", "class", "lambda", "and", "or", "not", "is", "None", "True", "False", "self",
            "global", "nonlocal", "pass", "del", "assert", "async", "as",
        ],
        "rust" => &[
            "fn", "let", "mut", "pub", "struct", "enum", "impl", "trait", "const", "static",
            "self", "Self", "crate", "super", "where", "as", "ref", "move", "dyn", "unsafe",
            "async", "type", "true", "false", "extern", "u8", "u16", "u32", "u64", "usize", "i32",
            "i64", "f32", "f64", "bool", "str", "String", "char",
        ],
        "sql" => &[
            "select", "where", "insert", "into", "values", "update", "set", "delete", "create",
            "table", "drop", "alter", "join", "left", "right", "inner", "outer", "on", "as", "and",
            "or", "not", "null", "is", "group", "by", "order", "having", "limit", "distinct",
            "union", "all", "primary", "key", "index", "view", "begin", "commit", "rollback",
            "like", "between",
        ],
        "shell" => &[
            "function", "local", "export", "echo", "exit", "set", "unset", "source", "readonly",
            "true", "false",
        ],
        "json" | "yaml" | "toml" => &["true", "false", "null"],
        _ => &[],
    }
}

/// Caracteres que pueden disfrazar el código (Trojan Source) o que no se ven.
pub fn is_deceptive(c: char) -> bool {
    matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}' | '\u{61c}' | '\u{feff}')
        || (c.is_control() && c != '\t')
}

pub fn spans(lang: &Lang, text: &str) -> Vec<Span> {
    let mut out = match (lang.id, lang.family) {
        ("text", _) => Vec::new(),
        ("markdown", _) => markdown(text),
        ("log", _) => log(text),
        ("xml" | "html", _) => markup(text),
        (_, Family::Text) => Vec::new(),
        _ => code(lang.id, text),
    };
    for (i, c) in text.char_indices().filter(|(_, c)| is_deceptive(*c)) {
        out.retain(|(r, _)| !r.contains(&i));
        out.push((i..i + c.len_utf8(), Kind::Danger));
    }
    out.sort_by_key(|(r, _)| r.start);
    out
}

/// Fin de una cadena que empieza en `from` con comilla `quote`.
fn string_end(text: &str, from: usize, quote: u8) -> usize {
    let bytes = text.as_bytes();
    let mut i = from + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    text.len()
}

fn word_end(text: &str, from: usize, extra: &[char]) -> usize {
    text[from..]
        .find(|c: char| !(c.is_alphanumeric() || c == '_' || extra.contains(&c)))
        .map_or(text.len(), |n| from + n)
}

fn code(lang: &str, text: &str) -> Vec<Span> {
    let words = keywords(lang);
    let (line, block): (&[&str], &[(&str, &str)]) = match lang {
        "python" | "yaml" | "toml" | "shell" => (&["#"], &[]),
        "sql" => (&["--"], &[("/*", "*/")]),
        "css" => (&[], &[("/*", "*/")]),
        _ => (&["//"], &[("/*", "*/")]),
    };
    let data = matches!(lang, "json" | "yaml" | "toml" | "css");
    let extra: &[char] = if data { &['-'] } else { &[] };
    let mut out = Vec::new();
    let mut i = 0;
    let mut key_allowed = true;
    while let Some(c) = text[i..].chars().next() {
        let rest = &text[i..];
        // En shell y YAML `#` solo abre comentario al empezar una palabra.
        let boundary =
            i == 0 || text[..i].ends_with(char::is_whitespace) || lang == "python" || line != ["#"];
        if boundary && line.iter().any(|p| rest.starts_with(p)) {
            out.push((i..text.len(), Kind::Comment));
            break;
        }
        if let Some((_, close)) = block.iter().find(|(open, _)| rest.starts_with(open)) {
            let end = rest[2..].find(close).map_or(text.len(), |n| i + n + 4);
            out.push((i..end, Kind::Comment));
            i = end;
            continue;
        }
        let quote = c == '"'
            || c == '`'
            || (c == '\'' && (lang != "rust" || rest[1..].chars().nth(1) == Some('\'')));
        if quote {
            let end = floor(text, string_end(text, i, c as u8));
            let key = data && key_allowed && text[end..].trim_start().starts_with([':', '=']);
            out.push((i..end, if key { Kind::Property } else { Kind::String }));
            key_allowed &= !key;
            i = end;
        } else if c.is_ascii_digit() || (lang == "css" && c == '#') {
            let end = word_end(text, i + 1, &['.', '%']);
            out.push((i..end, Kind::Number));
            i = end;
        } else if c.is_alphabetic() || c == '_' {
            let end = word_end(text, i, extra);
            let word = &text[i..end];
            let after = text[end..].trim_start();
            let is = |list: &[&str]| match lang {
                "sql" => list.iter().any(|w| w.eq_ignore_ascii_case(word)),
                _ => list.contains(&word),
            };
            let kind = if data && key_allowed && after.starts_with([':', '=']) {
                key_allowed = lang == "css";
                Some(Kind::Property)
            } else if is(words) {
                Some(Kind::Keyword)
            } else if !data && is(CONTROL) {
                Some(Kind::Control)
            } else if !data
                && (after.starts_with('(') || (lang == "rust" && after.starts_with("!(")))
            {
                Some(Kind::Function)
            } else {
                None
            };
            out.extend(kind.map(|k| (i..end, k)));
            i = end;
        } else {
            key_allowed |= matches!(c, '{' | ',' | ';' | '-');
            i += c.len_utf8();
        }
    }
    out
}

/// Una barra invertida al final puede saltar al medio de un carácter.
fn floor(text: &str, mut i: usize) -> usize {
    i = i.min(text.len());
    while !text.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn markup(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(n) = text[i..].find('<') {
        let start = i + n;
        if text[start..].starts_with("<!--") {
            let end = text[start..]
                .find("-->")
                .map_or(text.len(), |n| start + n + 3);
            out.push((start..end, Kind::Comment));
            i = end;
            continue;
        }
        let name = start + 1 + usize::from(text[start + 1..].starts_with(['/', '?', '!']));
        let mut at = word_end(text, name, &['-', ':']);
        out.push((name..at, Kind::Keyword));
        while let Some(c) = text[at..].chars().next() {
            match c {
                '>' => break,
                '"' | '\'' => {
                    let end = text[at + 1..].find(c).map_or(text.len(), |n| at + n + 2);
                    out.push((at..end, Kind::String));
                    at = end;
                }
                c if c.is_alphabetic() => {
                    let end = word_end(text, at, &['-', ':']);
                    out.push((at..end, Kind::Property));
                    at = end;
                }
                c => at += c.len_utf8(),
            }
        }
        i = at;
    }
    out
}

fn markdown(text: &str) -> Vec<Span> {
    let trimmed = text.trim_start();
    let indent = text.len() - trimmed.len();
    let level = trimmed.bytes().take_while(|b| *b == b'#').count();
    if (1..=6).contains(&level) && trimmed[level..].starts_with(' ') {
        return vec![(indent..text.len(), Kind::Heading)];
    }
    if trimmed.starts_with('>') {
        return vec![(indent..text.len(), Kind::Comment)];
    }
    if trimmed.starts_with("```") {
        return vec![(indent..text.len(), Kind::String)];
    }
    let mut out = Vec::new();
    let mut i = indent;
    if ["- ", "* ", "+ "].iter().any(|m| trimmed.starts_with(m)) {
        out.push((i..i + 1, Kind::Control));
        i += 1;
    }
    while let Some(c) = text[i..].chars().next() {
        let rest = &text[i..];
        let closed = |open: &str, close: &str| {
            rest[open.len()..]
                .find(close)
                .filter(|n| *n > 0)
                .map(|n| i + open.len() + n + close.len())
        };
        let hit = match c {
            '`' => closed("`", "`").map(|e| (e, Kind::String)),
            '*' if rest.starts_with("**") => closed("**", "**").map(|e| (e, Kind::Strong)),
            '[' => closed("[", "](")
                .and_then(|m| text[m..].find(')').map(|n| (m + n + 1, Kind::Keyword))),
            'h' if rest.starts_with("http://") || rest.starts_with("https://") => Some((
                i + rest.find(char::is_whitespace).unwrap_or(rest.len()),
                Kind::Keyword,
            )),
            _ => None,
        };
        match hit {
            Some((end, kind)) => {
                out.push((i..end, kind));
                i = end;
            }
            None => i += c.len_utf8(),
        }
    }
    out
}

fn log(text: &str) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        if c == '"' {
            let end = floor(text, string_end(text, i, b'"'));
            out.push((i..end, Kind::String));
            i = end;
        } else if c.is_ascii_digit() {
            let end = word_end(text, i, &['-', ':', '.', '+']);
            let stamp = text[i..end].contains([':', '-']);
            out.push((i..end, if stamp { Kind::Comment } else { Kind::Number }));
            i = end;
        } else if c.is_alphabetic() {
            let end = word_end(text, i, &[]);
            let kind = match text[i..end].to_ascii_uppercase().as_str() {
                "FATAL" | "CRITICAL" | "ERROR" | "ERR" => Some(Kind::Danger),
                "WARNING" | "WARN" => Some(Kind::Number),
                "INFO" | "NOTICE" => Some(Kind::Keyword),
                "DEBUG" | "TRACE" => Some(Kind::Comment),
                _ => None,
            };
            out.extend(kind.map(|k| (i..end, k)));
            i = end;
        } else {
            i += c.len_utf8();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::lang::{by_id, LANGUAGES};

    fn kinds<'a>(lang: &str, text: &'a str) -> Vec<(&'a str, Kind)> {
        let spans = spans(by_id(lang), text);
        spans.into_iter().map(|(r, k)| (&text[r], k)).collect()
    }

    #[test]
    fn basic_tokens() {
        use Kind::*;
        assert_eq!(
            kinds("json", r#"{"a": "b", "c": 12, "d": true}"#),
            [
                ("\"a\"", Property),
                ("\"b\"", String),
                ("\"c\"", Property),
                ("12", Number),
                ("\"d\"", Property),
                ("true", Keyword)
            ]
        );
        assert_eq!(
            kinds("rust", "if x(1) { // año"),
            [
                ("if", Control),
                ("x", Function),
                ("1", Number),
                ("// año", Comment)
            ]
        );
        assert_eq!(
            kinds("log", "ERROR \"x\""),
            [("ERROR", Danger), ("\"x\"", String)]
        );
        assert_eq!(kinds("text", "a\u{202e}b"), [("\u{202e}", Danger)]);
    }

    /// Ningún texto debe producir rangos inválidos, solapados o un bucle infinito.
    #[test]
    fn odd_input_gives_valid_ordered_spans() {
        let samples = [
            "\"\\ñ",
            "'\\",
            "<",
            "</",
            "<a ñ=\"x",
            "`a",
            "**a",
            "[a](b",
            "/*",
            "//",
            "#ñ",
            "\"\\",
            "- ",
            "ñ\u{200e}'ñ'",
            "h",
            "1.ñ",
            "\"a\u{7}\\",
        ];
        for lang in &LANGUAGES {
            for a in samples {
                for b in samples {
                    let text = format!("{a}{b}");
                    let mut end = 0;
                    for (r, _) in spans(lang, &text) {
                        assert!(r.start >= end && r.end >= r.start, "{} {text:?}", lang.id);
                        assert!(text.get(r.clone()).is_some(), "{} {text:?}", lang.id);
                        end = r.end;
                    }
                }
            }
        }
    }
}
