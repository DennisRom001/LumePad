import type { EditorState, StateEffect, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { scheduleSave } from "../lib/session";
import { useSettings } from "../store/settings";
import { getTab, useTabs, type Tab } from "../store/tabs";
import { useUi } from "../store/ui";
import { createState } from "./extensions";

interface Doc {
  state: EditorState;
  /** Texto tal como está en disco; null si se desconoce (borrador restaurado). */
  saved: Text | null;
  scroll?: StateEffect<unknown>;
  view?: EditorView;
}

/** El contenido vive fuera de React: escribir no vuelve a renderizar la interfaz. */
const docs = new Map<string, Doc>();
const COMPARE_LIMIT = 1_000_000;

export const getDoc = (id: string) => docs.get(id);
export const getView = (id: string | null | undefined) => (id ? docs.get(id)?.view : undefined);
export const dropDoc = (id: string) => void docs.delete(id);

export function createDoc(tab: Tab, text: string, onDisk: boolean) {
  const { id } = tab;
  const listener = EditorView.updateListener.of((u) => {
    const doc = docs.get(id);
    if (!doc) return;
    doc.state = u.state;
    if (u.docChanged) {
      refreshDirty(id);
      scheduleSave(id);
    } else if (u.selectionSet) {
      scheduleSave();
    }
    if ((u.docChanged || u.selectionSet || u.focusChanged) && u.view.hasFocus) publishPosition(u.state);
  });
  const state = createState(text, tab, useSettings.getState(), listener);
  docs.set(id, { state, saved: onDisk ? state.doc : null });
}

export function publishPosition(state: EditorState) {
  const { head } = state.selection.main;
  const line = state.doc.lineAt(head);
  const selected = state.selection.ranges.reduce((n, r) => n + r.to - r.from, 0);
  useUi.setState({ position: { line: line.number, col: head - line.from + 1, selected } });
}

function refreshDirty(id: string) {
  const doc = docs.get(id);
  const tab = getTab(id);
  if (!doc || !tab) return;
  const now = doc.state.doc;
  const dirty = tab.path
    ? !(doc.saved && doc.saved.length === now.length && now.length < COMPARE_LIMIT && doc.saved.eq(now))
    : now.length > 0;
  if (dirty !== tab.dirty) useTabs.getState().update(id, { dirty });
}

/** Se llama al terminar de guardar; `text` es lo que se escribió, que puede no ser lo último. */
export function markSaved(id: string, text: Text) {
  const doc = docs.get(id);
  if (!doc) return;
  doc.saved = text;
  useTabs.getState().update(id, { dirty: doc.state.doc !== text });
}

/** Cambia algo que no es texto (el fin de línea), pero obliga a guardar igual. */
export function markChanged(id: string) {
  const doc = docs.get(id);
  if (doc) doc.saved = null;
  const tab = getTab(id);
  if (tab?.path) useTabs.getState().update(id, { dirty: true });
  scheduleSave(id);
}
