<div align="center">

<img src="assets/icons/app/128x128@2x.png" alt="Lume Pad" width="112" />

# Lume Pad

**Editor de texto y código rápido y local, con un espacio de trabajo táctil, para Windows, macOS y Linux.**

[English](README.md) · **Español**

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-2e9e6b.svg)](LICENSE)
[![Última versión](https://img.shields.io/github/v/release/DennisRom001/LumePad?color=2e9e6b&label=versi%C3%B3n)](https://github.com/DennisRom001/LumePad/releases/latest)
[![Plataformas: Windows · macOS · Linux](https://img.shields.io/badge/plataformas-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-2e9e6b.svg)](#instalación)
[![CI](https://github.com/DennisRom001/LumePad/actions/workflows/ci.yml/badge.svg)](https://github.com/DennisRom001/LumePad/actions/workflows/ci.yml)
[![Hecho con Rust](https://img.shields.io/badge/hecho%20con-Rust-2e9e6b.svg)](https://www.rust-lang.org)

</div>

<!-- Descomentar cuando exista docs/demo.gif:
<p align="center"><img src="docs/demo.gif" alt="Demo de Lume Pad" width="820" /></p>
-->

---

Lume Pad parte de la idea de Notepad++ (abrir, escribir, cerrar y no perder nada) y le da la estética de un **Tactile Workspace**: una tarjeta de edición sobre una cuadrícula suave, una barra de pestañas que puedes poner en cualquier lado y temas claro y oscuro. Es un solo programa nativo escrito en Rust, sin motor de navegador: en Windows, ocho pestañas vacías ocupan unos 12 MB de memoria y no usan CPU en reposo.

## Características

- **Sesión persistente.** Cierra la ventana con cambios sin guardar y los encontrarás al volver a abrirla.
- **Barra de pestañas** arriba, abajo, a la izquierda o a la derecha.
- **Paleta de comandos** con todas las acciones y sus atajos.
- **Resaltado de sintaxis** para JSON, YAML, TOML, Markdown, logs, SQL, Python, Rust, JavaScript, HTML, CSS y más, además de formateo de JSON.
- **Respeta tus archivos.** Conserva la codificación (UTF-8, UTF-16, Windows-1252) y los finales de línea.
- **Archivos grandes.** Abre archivos de hasta 256 MB. Por encima de 10 MB se desactivan el resaltado y el ajuste de línea automático.
- **Actualizaciones automáticas firmadas.**
- **Local.** Sin cuenta ni telemetría. La única petición de red es la búsqueda de actualizaciones, y puedes desactivarla.

## Instalación

Descarga el instalador de tu sistema desde la [última versión](https://github.com/DennisRom001/LumePad/releases/latest).

| Sistema | Archivo | Notas |
|---|---|---|
| **Windows 10/11** (x64) | `LumePad_x.y.z_x64-setup.exe` o `LumePad_x.y.z_x64_en-US.msi` | No necesita nada más. |
| **macOS 11+** (Apple silicon e Intel) | `LumePad_x.y.z_universal.dmg` | Arrastra Lume Pad a Aplicaciones. |
| **Linux** (x86-64, Ubuntu 22.04 o posterior) | `LumePad_x.y.z_amd64.AppImage` o `.deb` | Mira abajo. |

**Windows.** El instalador no tiene un certificado comercial de firma de código, así que SmartScreen puede mostrar un aviso. Elige **Más información → Ejecutar de todas formas**. Si tienes activado el **Control inteligente de aplicaciones**, Windows puede bloquear la app sin opción de permitirla.

**macOS.** La app no está notarizada por Apple, así que el primer arranque se bloquea. Abre **Ajustes del Sistema → Privacidad y seguridad** y pulsa **Abrir igualmente**, o ejecuta una vez:

```bash
xattr -dr com.apple.quarantine "/Applications/Lume Pad.app"
```

**Linux.** Ejecuta la AppImage:

```bash
chmod +x LumePad_*_amd64.AppImage && ./LumePad_*_amd64.AppImage
```

o instala el paquete (los diálogos de abrir y guardar usan `xdg-desktop-portal`, incluido en GNOME y KDE):

```bash
sudo apt install ./LumePad_*_amd64.deb
```

## Actualizaciones

Lume Pad consulta GitHub Releases una vez cada vez que se abre. Si hay una versión nueva, aparece un botón en la barra de estado. También puedes comprobarlo a mano en **Ajustes → Buscar actualizaciones**, y desactivar ahí la comprobación automática.

No se descarga nada hasta que pulsas **Instalar y reiniciar**. Cada actualización se verifica con la llave pública incluida en la app antes de instalarse, y tus borradores se guardan antes de reiniciar.

## Cómo funciona la sesión

- Los cambios sin guardar se escriben como borradores en la carpeta de datos de la app (`session.json` y `drafts/`) poco después de que dejas de escribir, y se restauran la próxima vez que abres Lume Pad.
- El archivo original solo cambia al guardar con `Ctrl/Cmd + S`. Si otro programa lo modificó mientras tanto, Lume Pad pregunta antes de sobrescribirlo.
- Si un archivo mezcla finales de línea, pregunta antes de unificarlos.
- Si no se pueden escribir los borradores, por ejemplo porque el disco está lleno, te avisa en lugar de cerrarse sin más.

## Atajos de teclado

| Acción | Windows / Linux | macOS |
|---|---|---|
| Paleta de comandos | `Ctrl+K` | `⌘K` |
| Nueva / abrir / cerrar pestaña | `Ctrl+N` / `Ctrl+O` / `Ctrl+W` | `⌘N` / `⌘O` / `⌘W` |
| Guardar / guardar como | `Ctrl+S` / `Ctrl+Shift+S` | `⌘S` / `⇧⌘S` |
| Buscar / reemplazar | `Ctrl+F` / `Ctrl+H` | `⌘F` / `⌘H` |
| Pestaña siguiente / anterior | `Ctrl+Tab` / `Ctrl+Shift+Tab` | `⌃Tab` / `⌃⇧Tab` |
| Alternar ajuste de línea | `Alt+Z` | `⌥Z` |
| Formatear JSON | `Alt+Shift+F` | `⌥⇧F` |
| Texto: aumentar / reducir / normal | `Ctrl++` / `Ctrl+-` / `Ctrl+0` | `⌘+` / `⌘-` / `⌘0` |
| Ajustes | `Ctrl+,` | `⌘,` |

## Desarrollo

Solo necesitas [Rust](https://rustup.rs/) estable, 1.94 o posterior.

```bash
git clone https://github.com/DennisRom001/LumePad.git
cd LumePad
cargo run --release
```

| Comando | Qué hace |
|---|---|
| `cargo run --release` | Abre la app |
| `cargo test` | Ejecuta los tests |
| `cargo clippy --all-targets` | Revisa el código |
| `cargo packager --release` | Crea los instaladores en `target/packager/` (necesita `cargo install cargo-packager --version 0.11.8 --locked`) |

Para publicar una versión, pon el número en `Cargo.toml`, escribe `RELEASE_NOTES.md` y sube una etiqueta que coincida, como `v0.2.0`. GitHub Actions la compila, la prueba, la firma y la publica.

## Licencia

[MIT](LICENSE)
