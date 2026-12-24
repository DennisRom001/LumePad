# Lume Pad v0.2.0

[Español](#español) · [English](#english)

## Español

Lume Pad está reescrito por completo como aplicación nativa en Rust con [iced](https://iced.rs). Ya no usa WebView2, WebKit ni ningún otro motor web: es un solo programa y un solo proceso.

### Novedades

- **Mucho más ligero.** En Windows, ocho pestañas vacías ocupan unos 12 MB de memoria y no usan CPU en reposo.
- **Sin componentes extra.** Windows ya no necesita WebView2 y Linux ya no necesita WebKitGTK.
- **Archivos grandes.** Abre archivos de hasta 256 MB. El resaltado y el ajuste de línea automático se desactivan a partir de 10 MB.
- **Actualizaciones visibles.** Cuando hay una versión nueva aparece un botón en la barra de estado. Puedes desactivar la búsqueda automática en Ajustes.

### Lo que ya no está

Esta versión no tiene vista dividida, cursores múltiples ni compatibilidad con lectores de pantalla. Si dependes de algo de esto, quédate en la v0.1.0.

### Actualizar desde la v0.1.0

Usa **Ajustes → Buscar actualizaciones** o instala esta versión encima de la anterior. Usa la misma carpeta de datos, así que conserva la sesión, los ajustes y los borradores. Aun así, guarda antes los cambios importantes.

Las actualizaciones están firmadas con la misma llave que la v0.1.0.

### Avisos

- **Windows: instaladores sin certificado de firma de código.** SmartScreen puede mostrar un aviso: elige **Más información → Ejecutar de todas formas**. Si tienes activado **Smart App Control**, Windows puede bloquear Lume Pad sin opción de permitirlo. En ese caso no actualices desde la v0.1.0: si Windows bloquea el instalador, la app abierta puede dejar de responder.
- **macOS: app no notarizada por Apple.** El primer inicio se bloquea. Ábrela desde **Ajustes del Sistema → Privacidad y seguridad → Abrir igualmente**.

### Sin probar todavía

- **Apple Silicon:** el DMG es universal, pero solo se ha ejecutado en un Mac con Intel.
- **Linux con Wayland:** solo se ha probado con X11. Tampoco se han probado los diálogos de abrir y guardar, ni el reinicio después de actualizar la AppImage.

Si algo falla en estos sistemas, [abre una incidencia](https://github.com/DennisRom001/LumePad/issues).

---

## English

Lume Pad has been completely rewritten as a native Rust application using [iced](https://iced.rs). It no longer uses WebView2, WebKit or any other browser engine: it is a single program running as a single process.

### What's new

- **Much lighter.** On Windows, eight empty tabs take about 12 MB of memory and no CPU while idle.
- **No extra components.** Windows no longer needs WebView2, and Linux no longer needs WebKitGTK.
- **Large files.** Opens files up to 256 MB. Highlighting and automatic wrapping are turned off above 10 MB.
- **Visible updates.** A button appears in the status bar when there is a new version. You can turn off the automatic check in Ajustes (Settings).

### What's gone

This version has no split view, no multiple cursors and no screen reader support. If you rely on any of these, stay on v0.1.0.

### Updating from v0.1.0

Use **Ajustes → Buscar actualizaciones** (Settings → Check for updates), or install this version over the old one. It uses the same data folder, so your session, settings and drafts carry over. Save important changes first anyway.

Updates are signed with the same key as v0.1.0.

### Please note

- **Windows: the installers have no code-signing certificate.** SmartScreen may show a warning: choose **More info → Run anyway**. If **Smart App Control** is turned on, Windows can block Lume Pad with no way to allow it. In that case, do not update from v0.1.0: if Windows blocks the installer, the open app may stop responding.
- **macOS: the app is not notarized by Apple.** The first launch is blocked. Open it from **System Settings → Privacy & Security → Open Anyway**.

### Not tested yet

- **Apple Silicon:** the DMG is universal, but it has only been run on an Intel Mac.
- **Linux on Wayland:** only X11 has been tested. The open and save dialogs, and the restart after updating the AppImage, have not been tested either.

If something fails on these systems, please [open an issue](https://github.com/DennisRom001/LumePad/issues).
