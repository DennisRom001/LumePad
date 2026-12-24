// Comprobaciones y latest.json de las releases. Lo usan ci.yml y release.yml.
//   node scripts/release.mjs versions             las tres versiones coinciden
//   node scripts/release.mjs preflight v1.2.3     además: etiqueta, secretos y llaves
//   node scripts/release.mjs bundle v1.2.3 <origen> <destino>
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";

const fail = (message) => {
  console.error(`::error::${message}`);
  process.exit(1);
};
const json = (path) => JSON.parse(readFileSync(path, "utf8"));
const config = json("src-tauri/tauri.conf.json");

function versions() {
  const cargo = /^version\s*=\s*"([^"]+)"/m.exec(readFileSync("src-tauri/Cargo.toml", "utf8"))?.[1];
  const found = { "tauri.conf.json": config.version, "package.json": json("package.json").version, "Cargo.toml": cargo };
  if (new Set(Object.values(found)).size !== 1) fail(`Las versiones no coinciden: ${JSON.stringify(found)}`);
  return config.version;
}

/** Identificador de la llave dentro de una llave pública o una firma de minisign. */
function keyId(encoded) {
  const line = Buffer.from(encoded.trim(), "base64").toString("utf8").split("\n")[1] ?? "";
  return Buffer.from(line, "base64").subarray(2, 10).toString("hex");
}

function assertSignedByAppKey(signature, name) {
  const expected = keyId(config.plugins.updater.pubkey);
  if (expected.length !== 16) fail("plugins.updater.pubkey de tauri.conf.json no es una llave pública de Tauri");
  if (keyId(signature) !== expected) fail(`${name}: la firma no corresponde a la pubkey de tauri.conf.json`);
}

function assertTag(tag) {
  const version = versions();
  if (!/^v\d+\.\d+\.\d+$/.test(tag ?? "")) fail(`La etiqueta debe tener la forma v1.2.3, no "${tag}"`);
  if (tag !== `v${version}`) fail(`La etiqueta ${tag} no coincide con la versión ${version}`);
  return version;
}

function preflight(tag) {
  assertTag(tag);
  for (const name of ["TAURI_SIGNING_PRIVATE_KEY", "TAURI_SIGNING_PRIVATE_KEY_PASSWORD"]) {
    if (!process.env[name]) fail(`Falta el secreto ${name}`);
  }
  // Firmar un archivo de prueba detecta una contraseña o una llave equivocadas antes de compilar.
  const file = join(mkdtempSync(join(tmpdir(), "lumepad-")), "prueba.txt");
  writeFileSync(file, "Lume Pad");
  try {
    execFileSync(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", "signer", "sign", file], { stdio: ["ignore", "ignore", "inherit"] });
  } catch {
    fail("No se pudo firmar: revisa TAURI_SIGNING_PRIVATE_KEY y su contraseña");
  }
  assertSignedByAppKey(readFileSync(`${file}.sig`, "utf8"), "TAURI_SIGNING_PRIVATE_KEY");
}

// Cada copia busca primero la clave de su instalador y después la genérica.
const UPDATES = [
  [/-setup\.exe$/, ["windows-x86_64-nsis", "windows-x86_64"]],
  [/\.msi$/, ["windows-x86_64-msi"]],
  [/\.app\.tar\.gz$/, ["darwin-aarch64-app", "darwin-x86_64-app", "darwin-aarch64", "darwin-x86_64"]],
  [/\.AppImage$/, ["linux-x86_64-appimage", "linux-x86_64"]],
  [/\.deb$/, ["linux-x86_64-deb"]],
];

function bundle(tag, from, to) {
  const version = assertTag(tag);
  const files = readdirSync(from, { recursive: true, withFileTypes: true })
    .filter((f) => f.isFile())
    .map((f) => join(f.parentPath, f.name));
  const only = (pattern, from = files) => {
    const found = from.filter((f) => pattern.test(f));
    if (found.length !== 1) fail(`Se esperaba un archivo ${pattern} y hay ${found.length}`);
    return found[0];
  };
  // GitHub cambia los espacios de los nombres; aquí se quitan para que las URL sean exactas.
  const publish = (file) => {
    let name = basename(file).replaceAll(" ", "");
    if (name.endsWith(".app.tar.gz")) name = `LumePad_${version}_universal.app.tar.gz`;
    copyFileSync(file, join(to, name));
    return name;
  };

  mkdirSync(to, { recursive: true });
  publish(only(/\.dmg$/));
  const platforms = {};
  // Los artefactos propios llevan su firma al lado; las herramientas de Tauri, no.
  const signed = files.filter((f) => files.includes(`${f}.sig`));
  for (const [pattern, targets] of UPDATES) {
    const file = only(pattern, signed);
    const signature = readFileSync(`${file}.sig`, "utf8").trim();
    assertSignedByAppKey(signature, basename(file));
    const url = `https://github.com/${process.env.GITHUB_REPOSITORY}/releases/download/${tag}/${publish(file)}`;
    for (const target of targets) platforms[target] = { signature, url };
  }
  writeFileSync(
    join(to, "latest.json"),
    JSON.stringify({ version, notes: `Lume Pad ${tag}`, pub_date: new Date().toISOString(), platforms }, null, 2),
  );
}

const [command, ...args] = process.argv.slice(2);
const commands = { versions, preflight, bundle };
if (!commands[command]) fail(`Comando desconocido: ${command}`);
commands[command](...args);
console.log(`${command}: correcto`);
