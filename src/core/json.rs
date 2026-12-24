//! Formato de JSON que solo cambia los espacios: volver a generarlo redondearía números
//! largos (9007199254740993) y descartaría claves repetidas.

use serde::de::IgnoredAny;

const INDENT: usize = 2;
/// Más niveles no aumentan la sangría: 50.000 anidados ocuparían gigabytes solo en espacios.
const MAX_LEVEL: usize = 200;

/// El error es la línea y la columna donde el texto deja de ser JSON válido.
pub fn format(text: &str) -> Result<String, (usize, usize)> {
    serde_json::from_str::<IgnoredAny>(text).map_err(|e| (e.line(), e.column()))?;

    let bytes = text.as_bytes();
    let space = |b: u8| matches!(b, b' ' | b'\t' | b'\r' | b'\n');
    let mut out = String::with_capacity(text.len() * 2);
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth.min(MAX_LEVEL) * INDENT));
    };
    let mut depth = 0;
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        i += 1;
        match bytes[start] {
            b'"' => {
                while bytes[i] != b'"' {
                    i += if bytes[i] == b'\\' { 2 } else { 1 };
                }
                i += 1;
                out.push_str(&text[start..i]);
            }
            open @ (b'{' | b'[') => {
                out.push(open as char);
                while space(bytes[i]) {
                    i += 1;
                }
                if matches!(bytes[i], b'}' | b']') {
                    out.push(bytes[i] as char);
                    i += 1;
                } else {
                    depth += 1;
                    newline(&mut out, depth);
                }
            }
            close @ (b'}' | b']') => {
                depth -= 1;
                newline(&mut out, depth);
                out.push(close as char);
            }
            b',' => {
                out.push(',');
                newline(&mut out, depth);
            }
            b':' => out.push_str(": "),
            b if space(b) => {}
            _ => {
                while i < bytes.len() && !space(bytes[i]) && !b",]}".contains(&bytes[i]) {
                    i += 1;
                }
                out.push_str(&text[start..i]);
            }
        }
    }
    if text.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::format;

    #[test]
    fn only_changes_spaces() {
        let text = r#"{"a":9007199254740993,"a":[1.0,{ },[ ]],"ñ\"}":"x, {y}: \\","e":-1e5}"#;
        let expected = "{\n  \"a\": 9007199254740993,\n  \"a\": [\n    1.0,\n    {},\n    []\n  ],\n  \"ñ\\\"}\": \"x, {y}: \\\\\",\n  \"e\": -1e5\n}";
        assert_eq!(format(text).unwrap(), expected);
        assert_eq!(format(expected).unwrap(), expected);
        assert_eq!(format(" true\n").unwrap(), "true\n");
    }

    #[test]
    fn reports_where_it_breaks() {
        assert_eq!(format("{\n  \"a\": 1,\n}").unwrap_err().0, 3);
        assert!(format("").is_err());
        assert!(format("{} {}").is_err());
    }

    #[test]
    fn deep_nesting_does_not_overflow() {
        let deep = "[".repeat(50_000) + &"]".repeat(50_000);
        assert!(format(&deep).unwrap().len() < 100 * deep.len() * 5);
    }
}
