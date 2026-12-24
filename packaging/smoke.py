"""Prueba los instaladores de target/packager en una máquina desechable de GitHub Actions.

Instala la v0.1.0 publicada, la reemplaza por esta versión, abre un archivo con la app,
hace que se actualice sola desde un servidor local y la desinstala. No ejecutar en un
equipo con Lume Pad: usa la instalación y la sesión reales.
"""

import functools
import http.server
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
PACKAGES = ROOT / "target" / "packager"
KEY = ROOT / "target" / "prueba.key"
SHOTS = ROOT / "target" / "smoke"
WORK = pathlib.Path(tempfile.mkdtemp())
VERSION = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text("utf-8"), re.M)[1]
OLD = "https://github.com/DennisRom001/LumePad/releases/download/v0.1.0/LumePad_0.1.0_"
PORT = 47811


def run(*command, ok=True, timeout=300, **options):
    command = [str(c) for c in command]
    print("$", *command, flush=True)
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=timeout, **options)
    if ok and done.returncode:
        raise SystemExit(f"código {done.returncode}\n{done.stdout}\n{done.stderr}")
    return done.stdout.strip()


def wait(what, test, seconds=40):
    limit = time.time() + seconds
    while time.time() < limit:
        value = test()
        if value:
            print("  bien:", what, flush=True)
            return value
        time.sleep(0.5)
    shot("fallo")
    raise SystemExit(f"FALLO: {what}")


def package(suffix):
    found = [f for f in PACKAGES.iterdir() if f.name.endswith(suffix)]
    assert len(found) == 1, (suffix, found)
    return found[0]


def old(name):
    file = WORK / f"viejo-{name}"
    run("curl", "-fsSL", "--retry", "3", "-o", file, OLD + name)
    return file


def shot(name):
    SHOTS.mkdir(parents=True, exist_ok=True)
    file = SHOTS / f"{sys.platform}-{name}.png"
    if sys.platform == "win32":
        code = (
            "Add-Type -AssemblyName System.Drawing,System.Windows.Forms;"
            "$s=[Windows.Forms.Screen]::PrimaryScreen.Bounds;"
            "$b=New-Object Drawing.Bitmap $s.Width,$s.Height;"
            "[Drawing.Graphics]::FromImage($b).CopyFromScreen(0,0,0,0,$b.Size);"
            f"$b.Save('{file}')"
        )
        run("powershell", "-NoProfile", "-Command", code, ok=False)
    elif sys.platform == "darwin":
        run("screencapture", "-x", file, ok=False)
    else:
        run("import", "-window", "root", file, ok=False)


def text(name):
    file = WORK / name
    file.write_text("# Prueba\n¿Qué falta? ¡Añadir la señal! ñandú 👍\n", "utf-8")
    return file.resolve()


def session(data):
    try:
        return json.loads((data / "session.json").read_text("utf-8"))["tabs"]
    except (OSError, ValueError):
        return []


def has_tab(data, file):
    return any(t["path"] and pathlib.Path(t["path"]).name == file.name for t in session(data))


def seed(data):
    """Una sesión con un borrador, como la deja la v0.1.0."""
    tab = {
        "id": "b7a6e0f2-1111-4222-8333-444455556666", "title": "Sin título 1", "path": None,
        "key": None, "lang": "text", "encoding": "utf-8", "eol": "lf", "stamp": None,
        "mixedEol": False, "size": 0, "wrap": None, "dirty": True, "cursor": 0,
    }
    (data / "drafts").mkdir(parents=True, exist_ok=True)
    (data / "drafts" / f"{tab['id']}.txt").write_text("borrador ñandú", "utf-8")
    state = {"version": 1, "tabs": [tab], "left": tab["id"], "right": None, "split": False, "focused": "left"}
    (data / "session.json").write_text(json.dumps(state), "utf-8")


def drafts(data):
    return [f.read_text("utf-8") for f in (data / "drafts").glob("*")]


def self_update(target, kind, file, folder, env=None):
    """La versión de prueba (0.1.9) se actualiza a la de este commit, como desde Ajustes."""
    served = WORK / "servidor"
    served.mkdir(exist_ok=True)
    copy = served / f"nueva{file.suffix}"
    shutil.copyfile(file, copy)
    run("cargo-packager", "signer", "sign", "--private-key", KEY.read_text(), "--password", "prueba", copy)
    entry = {"signature": pathlib.Path(f"{copy}.sig").read_text().strip(), "url": f"http://127.0.0.1:{PORT}/{copy.name}", "format": kind}
    (served / "latest.json").write_text(json.dumps({"version": VERSION, "platforms": {target: entry}}))
    exe = "update_lab.exe" if sys.platform == "win32" else "update_lab"
    lab = folder / exe
    shutil.copy2(ROOT / "target" / "debug" / "examples" / exe, lab)
    print(run(lab, "--install", env={**os.environ, **(env or {})}))
    return lab


def serve():
    folder = WORK / "servidor"
    folder.mkdir(exist_ok=True)
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=folder)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def windows():
    import winreg

    data = pathlib.Path(os.environ["APPDATA"]) / "app.lumepad.desktop"
    folder = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Lume Pad"
    exe = folder / "lume-pad.exe"
    menu = pathlib.Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs"
    classes = r"Software\Classes"

    def value(root, path, name=""):
        try:
            with winreg.OpenKey(root, path) as key:
                return winreg.QueryValueEx(key, name)[0]
        except OSError:
            return None

    def installed():
        found = []
        for root in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
            base = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
            with winreg.OpenKey(root, base) as key:
                for i in range(winreg.QueryInfoKey(key)[0]):
                    sub = f"{base}\\{winreg.EnumKey(key, i)}"
                    if value(root, sub, "DisplayName") == "Lume Pad":
                        found.append(value(root, sub, "DisplayVersion"))
        return found

    def running():
        return "lume-pad.exe" in run("tasklist", "/FI", "IMAGENAME eq lume-pad.exe", ok=False)

    def close():
        run("taskkill", "/IM", "lume-pad.exe", ok=False)
        wait("la ventana se cierra sola", lambda: not running(), 15)

    def association(extension):
        return value(winreg.HKEY_CURRENT_USER, rf"{classes}\{extension}")

    print("== EXE: de la v0.1.0 a esta")
    winreg.SetValue(winreg.HKEY_CURRENT_USER, rf"{classes}\.toml", winreg.REG_SZ, "Otro.Programa")
    run(old("x64-setup.exe"), "/S")
    wait("v0.1.0 instalada", lambda: installed() == ["0.1.0"])
    seed(data)
    subprocess.Popen([str(package("-setup.exe")), "/P", "/UPDATE", "/R", "/ARGS"])
    wait("actualizada en el mismo sitio", lambda: installed() == [VERSION] and exe.exists(), 90)
    wait("se abre sola", running)
    assert "borrador ñandú" in drafts(data), drafts(data)
    time.sleep(3)
    shot("exe")

    note = text("nota de prueba.md")
    subprocess.Popen([str(exe), str(note)])
    wait("«Abrir con» llega a la ventana abierta", lambda: has_tab(data, note))
    close()

    print("== EXE: se actualiza sola")
    before = exe.stat().st_mtime_ns, exe.stat().st_ino
    key = winreg.CreateKey(winreg.HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Lume Pad")
    winreg.SetValueEx(key, "DisplayVersion", 0, winreg.REG_SZ, "0.1.9")
    for link in menu.rglob("Lume Pad.lnk"):
        link.unlink()
    lab = self_update("windows-x86_64-nsis", "nsis", package("-setup.exe"), folder)
    wait("instalada desde la propia app", lambda: installed() == [VERSION], 90)
    wait("se vuelve a abrir", running)
    print("  archivo", before, "->", (exe.stat().st_mtime_ns, exe.stat().st_ino))
    assert not list(menu.rglob("Lume Pad.lnk")), "no debe recrear accesos directos borrados"
    close()
    lab.unlink()

    print("== EXE: desinstalar")
    assert association(".toml") == "LumePad.TOML", association(".toml")
    run(folder / "uninstall.exe", "/S")
    wait("sin restos", lambda: not folder.exists() and not installed())
    assert association(".toml") == "Otro.Programa", association(".toml")
    assert association(".md") in (None, ""), association(".md")
    assert not list(menu.rglob("Lume Pad*")), list(menu.rglob("Lume Pad*"))
    assert "borrador ñandú" in drafts(data), "desinstalar no borra los borradores"

    print("== MSI: de la v0.1.0 a esta")
    run("msiexec", "/i", old("x64_en-US.msi"), "/qn", "/norestart")
    wait("v0.1.0 instalada", lambda: installed() == ["0.1.0"])
    log = WORK / "msi.log"
    run("msiexec", "/i", package(".msi"), "/passive", "/promptrestart", "AUTOLAUNCHAPP=True", "/l*v", log)
    wait("una sola copia, la nueva", lambda: installed() == [VERSION])
    wait("se abre sola", running)
    shot("msi")
    close()
    run("msiexec", "/x", package(".msi"), "/qn", "/norestart")
    wait("desinstalada", lambda: not installed())


def macos():
    data = pathlib.Path.home() / "Library/Application Support/app.lumepad.desktop"
    app = pathlib.Path("/Applications/Lume Pad.app")
    exe = app / "Contents/MacOS/lume-pad"

    def running():
        return bool(run("pgrep", "-x", "lume-pad", ok=False))

    def install(dmg):
        point = WORK / "imagen"
        run("hdiutil", "attach", dmg, "-nobrowse", "-readonly", "-mountpoint", point)
        if app.exists():
            shutil.rmtree(app)
        run("cp", "-R", point / "Lume Pad.app", app)
        run("hdiutil", "detach", point)

    def plist(name):
        return run("defaults", "read", app / "Contents/Info", name)

    def close():
        run("osascript", "-e", 'tell application "Lume Pad" to quit', ok=False)
        wait("Salir cierra la app", lambda: not running(), 15)

    print("== DMG: de la v0.1.0 a esta")
    install(old("universal.dmg"))
    assert plist("CFBundleShortVersionString") == "0.1.0"
    seed(data)
    install(package(".dmg"))
    assert plist("CFBundleShortVersionString") == VERSION
    run("codesign", "--verify", "--deep", "--strict", app)
    archs = run("lipo", "-archs", exe).split()
    assert sorted(archs) == ["arm64", "x86_64"], archs

    note = text("nota de prueba.md")
    run("open", "-a", app, note)
    wait("Finder abre el archivo al arrancar", lambda: has_tab(data, note))
    assert "borrador ñandú" in drafts(data), drafts(data)
    time.sleep(3)
    shot("dmg")
    other = text("otra.txt")
    run("open", "-a", app, other)
    wait("Finder abre otro con la app abierta", lambda: has_tab(data, other))
    close()

    print("== app: se actualiza sola")
    run("plutil", "-replace", "CFBundleShortVersionString", "-string", "0.1.9", app / "Contents/Info.plist")
    arch = "aarch64" if os.uname().machine == "arm64" else "x86_64"
    self_update(f"darwin-{arch}-app", "app", package(".app.tar.gz"), app / "Contents/MacOS")
    assert plist("CFBundleShortVersionString") == VERSION
    run("codesign", "--verify", "--deep", "--strict", app)
    run("open", app)
    wait("la versión nueva se abre", running)
    time.sleep(2)
    assert has_tab(data, note), session(data)
    close()


def linux():
    data = pathlib.Path.home() / ".local/share/app.lumepad.desktop"
    # Sin escritorio no hay quien pregunte antes de cerrar: basta con terminar el proceso.
    def stop(process):
        process.terminate()
        process.wait(10)

    def installed():
        return run("dpkg-query", "-W", "-f", "${Version}", "lume-pad", ok=False)

    print("== DEB: de la v0.1.0 a esta")
    env = {**os.environ, "DEBIAN_FRONTEND": "noninteractive"}

    # La v0.1.0 arrastra WebKit entero y los servidores de Ubuntu a veces van muy despacio.
    def apt(file):
        retry = ["-o", "Acquire::Retries=5", "-o", "Acquire::http::Timeout=30"]
        run("sudo", "-E", "apt-get", *retry, "install", "-y", file, env=env, timeout=1200)

    apt(old("amd64.deb"))
    assert installed() == "0.1.0", installed()
    seed(data)
    apt(package(".deb"))
    assert installed() == VERSION, installed()
    entry = pathlib.Path("/usr/share/applications/lume-pad.desktop")
    print(entry.read_text())
    run("desktop-file-validate", entry)
    assert "%F" in entry.read_text() or "%U" in entry.read_text() or "%f" in entry.read_text()
    missing = [l for l in run("ldd", "/usr/bin/lume-pad").splitlines() if "not found" in l]
    assert not missing, missing
    print(run("dpkg-deb", "-f", package(".deb")))

    note = text("nota de prueba.md")
    first = subprocess.Popen(["lume-pad", note.name], cwd=WORK)
    wait("abre un archivo con ruta relativa", lambda: has_tab(data, note))
    assert "borrador ñandú" in drafts(data), drafts(data)
    time.sleep(3)
    shot("deb")
    other = text("otra.txt")
    run("lume-pad", other)
    wait("la segunda instancia lo pasa a la primera", lambda: has_tab(data, other))
    print("  ventana:", run("xprop", "-root", "_NET_CLIENT_LIST", ok=False), run("xwininfo", "-root", "-tree", ok=False)[:1500])
    stop(first)
    run("sudo", "apt-get", "remove", "-y", "lume-pad")
    assert not pathlib.Path("/usr/bin/lume-pad").exists()

    print("== AppImage")
    image = WORK / "LumePad.AppImage"
    shutil.copyfile(package(".AppImage"), image)
    image.chmod(0o755)
    third = text("desde la imagen.txt")
    process = subprocess.Popen([str(image), third.name], cwd=WORK)
    wait("abre un archivo con ruta relativa", lambda: has_tab(data, third))
    time.sleep(2)
    shot("appimage")
    stop(process)
    run("pkill", "-x", "lume-pad", ok=False)

    print("== AppImage: se actualiza sola")
    image.write_bytes(b"version anterior")
    lab = self_update("linux-x86_64-appimage", "appimage", package(".AppImage"), WORK, {"APPIMAGE": str(image)})
    assert image.read_bytes() == package(".AppImage").read_bytes()
    assert os.access(image, os.X_OK)
    lab.unlink()


if __name__ == "__main__":
    if os.environ.get("GITHUB_ACTIONS") != "true":
        raise SystemExit("Solo para GitHub Actions: instala y desinstala Lume Pad de verdad.")
    # La caché de compilación puede traer capturas de otra ejecución.
    shutil.rmtree(SHOTS, ignore_errors=True)
    serve()
    {"win32": windows, "darwin": macos, "linux": linux}[sys.platform]()
    print("Instaladores: correcto")
