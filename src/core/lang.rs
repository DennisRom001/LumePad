//! Tipos de documento, deducidos de la extensión.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Text,
    Data,
    Code,
    Log,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lang {
    /// Identificador guardado en `session.json`.
    pub id: &'static str,
    pub label: &'static str,
    pub family: Family,
    ext: &'static [&'static str],
}

const fn lang(
    id: &'static str,
    label: &'static str,
    family: Family,
    ext: &'static [&'static str],
) -> Lang {
    Lang {
        id,
        label,
        family,
        ext,
    }
}

pub static LANGUAGES: [Lang; 15] = [
    lang("text", "Texto plano", Family::Text, &["txt"]),
    lang("markdown", "Markdown", Family::Text, &["md", "markdown"]),
    lang(
        "json",
        "JSON",
        Family::Data,
        &["json", "jsonc", "webmanifest"],
    ),
    lang("yaml", "YAML", Family::Data, &["yaml", "yml"]),
    lang("toml", "TOML", Family::Data, &["toml"]),
    lang("xml", "XML", Family::Data, &["xml", "svg", "xsd", "xsl"]),
    lang(
        "javascript",
        "JavaScript",
        Family::Code,
        &["js", "jsx", "mjs", "cjs"],
    ),
    lang(
        "typescript",
        "TypeScript",
        Family::Code,
        &["ts", "tsx", "mts", "cts"],
    ),
    lang("python", "Python", Family::Code, &["py", "pyw"]),
    lang("rust", "Rust", Family::Code, &["rs"]),
    lang("html", "HTML", Family::Code, &["html", "htm"]),
    lang("css", "CSS", Family::Code, &["css"]),
    lang("log", "Log", Family::Log, &["log"]),
    lang("sql", "SQL", Family::Log, &["sql"]),
    lang("shell", "Shell", Family::Log, &["sh", "bash", "zsh"]),
];

pub fn detect(name: &str) -> &'static Lang {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    LANGUAGES
        .iter()
        .find(|l| ext.as_deref().is_some_and(|e| l.ext.contains(&e)))
        .unwrap_or(&LANGUAGES[0])
}

pub fn by_id(id: &str) -> &'static Lang {
    LANGUAGES
        .iter()
        .find(|l| l.id == id)
        .unwrap_or(&LANGUAGES[0])
}

impl Lang {
    /// La habitual al guardar un archivo nuevo.
    pub fn extension(&self) -> &'static str {
        self.ext[0]
    }
}

impl std::fmt::Display for Lang {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label)
    }
}
