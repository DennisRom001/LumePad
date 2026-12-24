import { open, save } from "@tauri-apps/plugin-dialog";
import { createDoc, dropDoc, getDoc, getView, markChanged, markSaved } from "../editor/documents";
import { isLarge, wrapsLines } from "../editor/extensions";
import { useSettings } from "../store/settings";
import { activeTab, fileTab, fromInfo, getTab, untitledTab, useTabs, type Tab } from "../store/tabs";
import { ask, toast } from "../store/ui";
import { detectLanguage, LANGUAGES, type LangId } from "./file-types";
import { inTauri, readDraft, readFile, saveFile, toIpcError } from "./ipc";
import { formatJson } from "./json-format";
import { flushSession, sessionIsSafe } from "./session";

const store = () => useTabs.getState();

export function newTab() {
  store().add(untitledTab(store().tabs));
}

/** Carga el texto de una pestaña restaurada la primera vez que se muestra. */
export async function loadTab(id: string) {
  const tab = getTab(id);
  if (!tab || tab.status === "loading" || getDoc(id)) return;
  store().update(id, { status: "loading", error: undefined });
  try {
    if (tab.dirty || !tab.path) {
      const text = tab.dirty ? await readDraft(id) : "";
      createDoc({ ...tab, size: text.length }, text, false);
      store().update(id, { size: text.length, status: "ready" });
    } else {
      const { info, text } = await readFile(tab.path);
      createDoc({ ...tab, size: info.size }, text, true);
      store().update(id, { ...fromInfo(info), status: "ready" });
    }
  } catch (e) {
    store().update(id, { status: "error", error: toIpcError(e).message });
  }
}

export async function openPaths(paths: string[]) {
  for (const path of paths) {
    try {
      const { info, text } = await readFile(path);
      const existing = store().tabs.find((t) => t.key === info.key);
      if (existing) {
        store().activate(existing.id);
        continue;
      }
      const blank = activeTab();
      const tab: Tab = { ...fileTab(info), status: "ready" };
      createDoc(tab, text, true);
      store().add(tab);
      // Una pestaña vacía sin usar se reemplaza en lugar de quedar suelta.
      if (blank && !blank.path && !blank.dirty) remove(blank.id);
      if (isLarge(tab)) toast("Archivo grande: abierto sin resaltado para mantener la fluidez");
    } catch (e) {
      toast(`${path.split(/[\\/]/).pop()}: ${toIpcError(e).message}`, true);
    }
  }
}

export async function openDialog() {
  if (!inTauri) return;
  const picked = await open({ multiple: true, title: "Abrir archivos" });
  if (picked) await openPaths(picked);
}

const saving = new Set<string>();
let acceptedNoBackup = false;

/** Devuelve true si el archivo quedó guardado. */
export async function saveTab(id: string, saveAs = false): Promise<boolean> {
  const tab = getTab(id);
  const doc = getDoc(id);
  if (!inTauri || !tab || !doc || saving.has(id)) return false;

  saving.add(id);
  try {
    let path = tab.path;
    if (!path || saveAs) {
      const ext = LANGUAGES[tab.lang].ext[0];
      path = await save({ title: "Guardar como", defaultPath: tab.path ?? `${tab.title}.${ext}` });
      if (!path) return false;
    }
    await flushSession();
    if (!(await confirmNoBackup()) || !(await confirmEol(id))) return false;
    return await write(id, path, path === tab.path);
  } finally {
    saving.delete(id);
  }
}

/** Sin borrador, un corte durante el guardado podría perder el texto: decide el usuario. */
async function confirmNoBackup(): Promise<boolean> {
  if (sessionIsSafe() || acceptedNoBackup) return true;
  const answer = await ask({
    title: "No hay copia de respaldo",
    body: "No se pudo guardar el borrador; quizá el disco esté lleno. Si el guardado se interrumpe, el archivo podría quedar incompleto.",
    actions: [{ id: "save", label: "Guardar de todos modos", danger: true }],
  });
  return (acceptedNoBackup = answer === "save");
}

async function confirmEol(id: string): Promise<boolean> {
  const tab = getTab(id);
  if (!tab?.mixedEol) return true;
  const eol = tab.eol.toUpperCase();
  const answer = await ask({
    title: "Se unificarán los finales de línea",
    body: `${tab.title} mezcla varios tipos de fin de línea. Al guardar, todos pasarán a ${eol}.`,
    actions: [{ id: "save", label: `Guardar con ${eol}` }],
  });
  return answer === "save";
}

async function write(id: string, path: string, checkConflict: boolean): Promise<boolean> {
  const tab = getTab(id)!;
  const text = getDoc(id)!.state.doc;
  try {
    const info = await saveFile(
      { path, encoding: tab.encoding, eol: tab.eol, expectedStamp: checkConflict ? (tab.stamp ?? "") : undefined },
      text.toString(),
    );
    const renamed = path !== tab.path;
    store().update(id, { ...fromInfo(info), ...(renamed && { lang: detectLanguage(info.name) }) });
    markSaved(id, text);
    const twin = store().tabs.find((t) => t.id !== id && t.key === info.key && !t.dirty);
    if (twin) remove(twin.id);
    return true;
  } catch (e) {
    const error = toIpcError(e);
    if (error.kind === "conflict") {
      const answer = await ask({
        title: `${tab.title} cambió en disco`,
        body: "Otro programa modificó el archivo desde que lo abriste. Si lo sobrescribes, se pierden esos cambios.",
        actions: [
          { id: "copy", label: "Guardar como…" },
          { id: "overwrite", label: "Sobrescribir", danger: true },
        ],
      });
      if (answer === "overwrite") return write(id, path, false);
      if (answer === "copy") {
        const other = await save({ title: "Guardar como", defaultPath: path });
        return other ? write(id, other, false) : false;
      }
      return false;
    }
    if (error.kind === "unencodable") {
      const answer = await ask({
        title: "Este archivo necesita UTF-8",
        body: `${error.message}. Conviértelo a UTF-8 para conservar todo el texto.`,
        actions: [{ id: "utf8", label: "Guardar en UTF-8" }],
      });
      if (answer !== "utf8") return false;
      store().update(id, { encoding: "utf-8" });
      return write(id, path, checkConflict);
    }
    toast(`No se pudo guardar ${tab.title}: ${error.message}`, true);
    return false;
  }
}

function remove(id: string) {
  store().remove(id);
  dropDoc(id);
}

export async function closeTab(id: string) {
  const tab = getTab(id);
  if (!tab) return;
  if (tab.dirty) {
    store().activate(id);
    const answer = await ask({
      title: `¿Guardar ${tab.title}?`,
      body: "Al cerrar la pestaña se descarta su borrador.",
      actions: [
        { id: "save", label: "Guardar" },
        { id: "discard", label: "No guardar", danger: true },
      ],
    });
    if (answer === "cancel") return;
    if (answer === "save") {
      if (!getDoc(id)) await loadTab(id);
      if (!(await saveTab(id))) return;
    }
  }
  remove(id);
}

export async function reloadTab(id: string) {
  const tab = getTab(id);
  if (!tab?.path) return;
  if (tab.dirty) {
    const answer = await ask({
      title: `¿Recargar ${tab.title}?`,
      body: "Se perderán los cambios que no has guardado.",
      actions: [{ id: "reload", label: "Recargar", danger: true }],
    });
    if (answer !== "reload") return;
  }
  try {
    const { info, text } = await readFile(tab.path);
    const cursor = getDoc(id)?.state.selection.main.head ?? 0;
    // Pasar por "loading" desmonta el editor antes de cambiar su documento.
    store().update(id, { ...fromInfo(info), dirty: false, cursor, status: "loading" });
    dropDoc(id);
    createDoc(getTab(id)!, text, true);
    store().update(id, { status: "ready" });
  } catch (e) {
    toast(`No se pudo recargar: ${toIpcError(e).message}`, true);
  }
}

export function formatActive() {
  const tab = activeTab();
  const view = getView(tab?.id);
  if (!tab || !view) return;
  const before = view.state.doc.toString();
  try {
    const after = formatJson(before);
    if (after !== before) {
      const head = Math.min(view.state.selection.main.head, after.length);
      view.dispatch({ changes: { from: 0, to: before.length, insert: after }, selection: { anchor: head } });
    }
    if (tab.lang === "text") setLanguage(tab.id, "json");
  } catch (e) {
    toast(`JSON no válido: ${(e as Error).message}`, true);
  }
}

export function setLanguage(id: string, lang: LangId) {
  store().update(id, { lang });
}

export function toggleWrap() {
  const tab = activeTab();
  if (tab) store().update(tab.id, { wrap: !wrapsLines(tab, useSettings.getState()) });
}

export function toggleEol() {
  const tab = activeTab();
  if (!tab || !getDoc(tab.id)) return;
  store().update(tab.id, { eol: tab.eol === "lf" ? "crlf" : "lf" });
  markChanged(tab.id);
}

export function cycleTab(step: 1 | -1) {
  const { tabs } = store();
  const index = tabs.findIndex((t) => t.id === activeTab()?.id);
  const next = tabs[(index + step + tabs.length) % tabs.length];
  if (next) store().activate(next.id);
}

export const focusEditor = () => getView(activeTab()?.id)?.focus();
