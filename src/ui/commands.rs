//! Única lista de comandos: la usan la paleta, los atajos y los textos de ayuda.

use crate::core::settings::{Dock, Theme};
use iced::keyboard::{
    key::{Named, Physical},
    Key, Modifiers,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    New,
    Open,
    Save,
    SaveAs,
    Close,
    FormatJson,
    Find,
    Replace,
    Wrap,
    Eol,
    Reload,
    Next,
    Previous,
    Theme(Theme),
    Dock(Dock),
    Numbers,
    WrapText,
    WrapCode,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    CheckUpdates,
    UpdatesOnStartup,
    Settings,
    Palette,
}

pub struct Entry {
    pub command: Command,
    pub label: &'static str,
    /// El primero es el que se muestra; los demás son alternativas.
    keys: &'static [&'static str],
}

const fn entry(command: Command, label: &'static str, keys: &'static [&'static str]) -> Entry {
    Entry {
        command,
        label,
        keys,
    }
}

pub static COMMANDS: &[Entry] = &[
    entry(Command::New, "Nueva pestaña", &["Mod-N", "Mod-T"]),
    entry(Command::Open, "Abrir archivo…", &["Mod-O"]),
    entry(Command::Save, "Guardar", &["Mod-S"]),
    entry(Command::SaveAs, "Guardar como…", &["Mod-Shift-S"]),
    entry(Command::Close, "Cerrar pestaña", &["Mod-W"]),
    entry(Command::FormatJson, "Formatear JSON", &["Alt-Shift-F"]),
    entry(Command::Find, "Buscar", &["Mod-F"]),
    entry(Command::Replace, "Buscar y reemplazar", &["Mod-H"]),
    entry(Command::Wrap, "Alternar ajuste de línea", &["Alt-Z"]),
    entry(Command::Eol, "Cambiar fin de línea (LF / CRLF)", &[]),
    entry(Command::Reload, "Recargar desde disco", &[]),
    entry(Command::Next, "Pestaña siguiente", &["Ctrl-Tab"]),
    entry(Command::Previous, "Pestaña anterior", &["Ctrl-Shift-Tab"]),
    entry(Command::Theme(Theme::Light), "Tema claro", &[]),
    entry(Command::Theme(Theme::Dark), "Tema oscuro", &[]),
    entry(Command::Theme(Theme::System), "Tema del sistema", &[]),
    entry(Command::Dock(Dock::Top), "Pestañas: arriba", &[]),
    entry(Command::Dock(Dock::Bottom), "Pestañas: abajo", &[]),
    entry(Command::Dock(Dock::Left), "Pestañas: izquierda", &[]),
    entry(Command::Dock(Dock::Right), "Pestañas: derecha", &[]),
    entry(Command::Numbers, "Alternar números de línea en textos", &[]),
    entry(
        Command::WrapText,
        "Alternar ajuste de línea en todos los textos",
        &[],
    ),
    entry(
        Command::WrapCode,
        "Alternar ajuste de línea en código y datos",
        &[],
    ),
    entry(
        Command::ZoomIn,
        "Aumentar texto",
        &["Mod-+", "Mod-=", "Mod-Shift-+", "Mod-Shift-="],
    ),
    entry(Command::ZoomOut, "Reducir texto", &["Mod--"]),
    entry(Command::ZoomReset, "Tamaño de texto normal", &["Mod-0"]),
    entry(Command::CheckUpdates, "Buscar actualizaciones", &[]),
    entry(
        Command::UpdatesOnStartup,
        "Alternar buscar actualizaciones al abrir",
        &[],
    ),
    entry(Command::Settings, "Ajustes", &["Mod-,"]),
    #[cfg(target_os = "macos")]
    entry(Command::Palette, "Paleta de comandos", &["Mod-K"]),
    #[cfg(not(target_os = "macos"))]
    entry(
        Command::Palette,
        "Paleta de comandos",
        &["Mod-K", "Mod-Shift-P"],
    ),
];

/// La tecla puede ser el propio guion: "Mod--".
fn parse(combo: &str) -> (Modifiers, &str) {
    let cut = combo[..combo.len() - 1].rfind('-').map_or(0, |i| i + 1);
    let modifiers = combo[..cut].split('-').fold(Modifiers::empty(), |m, part| {
        m | match part {
            // Cmd en macOS y Ctrl en Windows y Linux.
            "Mod" => Modifiers::COMMAND,
            "Ctrl" => Modifiers::CTRL,
            "Shift" => Modifiers::SHIFT,
            "Alt" => Modifiers::ALT,
            _ => Modifiers::empty(),
        }
    });
    (modifiers, &combo[cut..])
}

/// El comando de una combinación de teclas.
pub fn shortcut(key: &Key, physical: Physical, modifiers: Modifiers) -> Option<Command> {
    if !(modifiers.control() || modifiers.alt() || modifiers.logo()) {
        return None;
    }
    let same = |wanted: &str| match key {
        Key::Named(Named::Tab) => wanted == "Tab",
        Key::Named(_) | Key::Unidentified => false,
        // En macOS, Alt+letra produce un símbolo: también vale la tecla física.
        Key::Character(c) => {
            let latin = key.to_latin(physical).filter(char::is_ascii_alphabetic);
            c.eq_ignore_ascii_case(wanted)
                || latin.is_some_and(|l| wanted.eq_ignore_ascii_case(l.encode_utf8(&mut [0; 4])))
        }
    };
    let hit = |combo: &&str| {
        let (wanted, key) = parse(combo);
        wanted == modifiers && same(key)
    };
    let entry = COMMANDS.iter().find(|e| e.keys.iter().any(hit))?;
    Some(entry.command)
}

/// Cómo se escribe el atajo en este sistema: «Ctrl+Shift+S» o «⇧⌘S».
pub fn keys(command: Command) -> Option<String> {
    let entry = COMMANDS.iter().find(|e| e.command == command)?;
    let (modifiers, key) = parse(entry.keys.first()?);
    let mac = cfg!(target_os = "macos");
    let mut out = String::new();
    for (flag, name, symbol) in [
        (Modifiers::CTRL, "Ctrl+", "⌃"),
        (Modifiers::ALT, "Alt+", "⌥"),
        (Modifiers::SHIFT, "Shift+", "⇧"),
        (Modifiers::LOGO, "Win+", "⌘"),
    ] {
        if modifiers.contains(flag) {
            out.push_str(if mac { symbol } else { name });
        }
    }
    Some(out + key)
}

/// «Guardar (Ctrl+S)», para los botones.
pub fn hint(label: &str, command: Command) -> String {
    match keys(command) {
        Some(keys) => format!("{label} ({keys})"),
        None => label.to_owned(),
    }
}

/// Sin tildes ni mayúsculas, para buscar «pestana» y encontrar «Pestaña».
pub fn fold(text: &str) -> String {
    let plain = |c| match c {
        'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    };
    text.to_lowercase().chars().map(plain).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::keyboard::key::{Code, NativeCode};

    const NONE: Physical = Physical::Unidentified(NativeCode::Unidentified);

    fn press(key: &str, modifiers: Modifiers) -> Option<Command> {
        shortcut(&Key::Character(key.into()), NONE, modifiers)
    }

    #[test]
    fn requested_shortcuts() {
        let cmd = Modifiers::COMMAND;
        for (key, command) in [
            ("n", Command::New),
            ("o", Command::Open),
            ("s", Command::Save),
            ("w", Command::Close),
            ("f", Command::Find),
            ("-", Command::ZoomOut),
            ("+", Command::ZoomIn),
            (",", Command::Settings),
        ] {
            assert_eq!(press(key, cmd), Some(command), "{key}");
        }
        assert_eq!(press("S", cmd | Modifiers::SHIFT), Some(Command::SaveAs));
        let tab = Key::Named(Named::Tab);
        let ctrl = Modifiers::CTRL;
        assert_eq!(shortcut(&tab, NONE, ctrl), Some(Command::Next));
        let back = ctrl | Modifiers::SHIFT;
        assert_eq!(shortcut(&tab, NONE, back), Some(Command::Previous));
    }

    #[test]
    fn typing_is_never_a_command() {
        assert_eq!(press("n", Modifiers::empty()), None);
        assert_eq!(press("N", Modifiers::SHIFT), None);
        // AltGr llega como Ctrl+Alt: con él se escriben @, # o €.
        assert_eq!(press("e", Modifiers::CTRL | Modifiers::ALT), None);
        assert_eq!(
            shortcut(&Key::Named(Named::Tab), NONE, Modifiers::ALT),
            None
        );
    }

    #[test]
    fn other_layouts_use_the_physical_key() {
        let key = Key::Character("с".into());
        let physical = Physical::Code(Code::KeyS);
        assert_eq!(
            shortcut(&key, physical, Modifiers::COMMAND),
            Some(Command::Save)
        );
    }

    #[test]
    fn labels() {
        assert_eq!(fold("Pestaña SIGUIENTE"), "pestana siguiente");
        #[cfg(not(target_os = "macos"))]
        assert_eq!(hint("Guardar", Command::SaveAs), "Guardar (Ctrl+Shift+S)");
        assert_eq!(keys(Command::Eol), None);
    }
}
