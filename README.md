<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Lume Pad" width="112" />

# Lume Pad

**A fast, local text and code editor with a tactile workspace, for Windows, macOS and Linux.**

**English** · [Español](README.es.md)

[![License: MIT](https://img.shields.io/badge/license-MIT-2e9e6b.svg)](LICENSE)
[![Latest release](https://img.shields.io/github/v/release/DennisRom001/LumePad?color=2e9e6b)](https://github.com/DennisRom001/LumePad/releases/latest)
[![Platforms: Windows · macOS · Linux](https://img.shields.io/badge/platforms-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-2e9e6b.svg)](#installation)
[![CI](https://github.com/DennisRom001/LumePad/actions/workflows/ci.yml/badge.svg)](https://github.com/DennisRom001/LumePad/actions/workflows/ci.yml)
[![Built with Tauri 2](https://img.shields.io/badge/built%20with-Tauri%202-2e9e6b.svg)](https://tauri.app)

</div>

<!-- Uncomment once docs/demo.gif exists:
<p align="center"><img src="docs/demo.gif" alt="Lume Pad demo" width="820" /></p>
-->

---

Lume Pad takes the approach of Notepad++ (open it, type, close it, lose nothing) and gives it the look of a **Tactile Workspace**: editor cards on a soft grid, a tab dock you can place on any side, and light and dark themes. It runs on Tauri 2 and Rust, using the web view your system already has instead of bundling a browser.

The interface is currently in Spanish.

## Features

- **Persistent session.** Close the window with unsaved work and find it again when you reopen.
- **Split view** and a tab dock at the top, bottom, left or right.
- **Command palette** with every action and its shortcut.
- **Syntax highlighting** for JSON, YAML, TOML, Markdown, logs, SQL, Python, Rust, JavaScript, HTML, CSS and more, plus JSON formatting.
- **Respects your files.** Encoding (UTF-8, UTF-16, Windows-1252) and line endings are kept as they were.
- **Large files.** Opens files up to 256 MB. Highlighting and automatic wrapping are turned off above 10 MB.
- **Signed automatic updates.**
- **Local.** No account and no telemetry. The only network request is the update check, which you can turn off.

## Installation

Download the installer for your system from the [latest release](https://github.com/DennisRom001/LumePad/releases/latest).

| System | File | Notes |
|---|---|---|
| **Windows 10/11** (x64) | `LumePad_x.y.z_x64-setup.exe` or `LumePad_x.y.z_x64_en-US.msi` | Installs WebView2 if it is missing. |
| **macOS 13.3+** (Apple silicon and Intel) | `LumePad_x.y.z_universal.dmg` | Drag Lume Pad to Applications. |
| **Linux** (x86-64, Ubuntu 22.04 or newer) | `LumePad_x.y.z_amd64.AppImage` or `.deb` | See below. |

**Windows.** The installer has no commercial code-signing certificate, so SmartScreen may show a warning. Choose **More info → Run anyway**. If **Smart App Control** is turned on, Windows can block the app with no way to allow it.

**macOS.** The app is not notarized by Apple, so the first launch is blocked. Open **System Settings → Privacy & Security** and click **Open Anyway**, or run once:

```bash
xattr -dr com.apple.quarantine "/Applications/Lume Pad.app"
```

**Linux.** Run the AppImage:

```bash
chmod +x LumePad_*_amd64.AppImage && ./LumePad_*_amd64.AppImage
```

or install the package:

```bash
sudo apt install ./LumePad_*_amd64.deb
```

## Updates

Lume Pad checks GitHub Releases once each time it opens. When there is a new version, a button appears in the status bar. You can also check by hand in **Ajustes → Buscar actualizaciones**, and turn off the automatic check there.

Nothing is downloaded until you click **Instalar y reiniciar**. Every update is verified against the public key built into the app before it is installed, and your drafts are saved before the restart.

## How the session works

- Unsaved changes are written as drafts to the app's data folder (`session.json` and `drafts/`) moments after you stop typing, and restored the next time you open Lume Pad.
- Your original file only changes when you save with `Ctrl/Cmd + S`. If another program changed it in the meantime, Lume Pad asks before overwriting.
- If a file mixes line endings, it asks before unifying them.
- If drafts cannot be written, for example because the disk is full, it warns you instead of closing silently.

## Keyboard shortcuts

| Action | Windows / Linux | macOS |
|---|---|---|
| Command palette | `Ctrl+K` | `⌘K` |
| New / open / close tab | `Ctrl+N` / `Ctrl+O` / `Ctrl+W` | `⌘N` / `⌘O` / `⌘W` |
| Save / save as | `Ctrl+S` / `Ctrl+Shift+S` | `⌘S` / `⇧⌘S` |
| Find / replace | `Ctrl+F` / `Ctrl+H` | `⌘F` / `⌘H` |
| Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` | `⌃Tab` / `⌃⇧Tab` |
| Split view | `Ctrl+\` | `⌘\` |
| Toggle line wrap | `Alt+Z` | `⌥Z` |
| Format JSON | `Alt+Shift+F` | `⌥⇧F` |
| Text size: larger / smaller / reset | `Ctrl++` / `Ctrl+-` / `Ctrl+0` | `⌘+` / `⌘-` / `⌘0` |
| Settings | `Ctrl+,` | `⌘,` |

## Development

You need Node.js 22.12 or newer, stable [Rust](https://rustup.rs/) (1.94 or newer) and the [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your system.

```bash
git clone https://github.com/DennisRom001/LumePad.git
cd LumePad
npm install
npm run tauri dev
```

| Command | What it does |
|---|---|
| `npm run tauri dev` | Runs the app with hot reload |
| `npm run tauri build` | Builds the installers in `src-tauri/target/release/bundle/` |
| `npm test` | Interface tests |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust tests (run `npm run build` first) |

To release a version, set the same number in `package.json`, `src-tauri/tauri.conf.json` and `src-tauri/Cargo.toml`, then push a matching tag such as `v0.1.0`. GitHub Actions builds, signs and publishes it.

## License

[MIT](LICENSE)
