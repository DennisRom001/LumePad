import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, indentOnInput } from "@codemirror/language";
import { highlightSelectionMatches, search } from "@codemirror/search";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import {
  crosshairCursor, drawSelection, dropCursor, EditorView, highlightActiveLine, highlightActiveLineGutter,
  highlightSpecialChars,   keymap, lineNumbers, rectangularSelection,
} from "@codemirror/view";
import { familyOf } from "../lib/file-types";
import type { Settings } from "../store/settings";
import type { Tab } from "../store/tabs";
import { editorTheme } from "./theme";

/** Por encima de este tamaño se prioriza la fluidez: sin resaltado ni ajuste de línea. */
export const LARGE_FILE = 10 * 1024 * 1024;

export const language = new Compartment();
const wrapping = new Compartment();
const gutter = new Compartment();

export const isLarge = (tab: Tab) => tab.size > LARGE_FILE;

export function wrapsLines(tab: Tab, s: Settings): boolean {
  if (tab.wrap !== null) return tab.wrap;
  if (isLarge(tab)) return false;
  return familyOf(tab.lang) === "text" ? s.wrapText : s.wrapCode;
}

const wrapExtension = (tab: Tab, s: Settings) => (wrapsLines(tab, s) ? EditorView.lineWrapping : []);
const gutterExtension = (tab: Tab, s: Settings) =>
  familyOf(tab.lang) !== "text" || s.textLineNumbers ? [lineNumbers(), highlightActiveLineGutter()] : [];

export const viewOptions = (tab: Tab, s: Settings) => [
  wrapping.reconfigure(wrapExtension(tab, s)),
  gutter.reconfigure(gutterExtension(tab, s)),
];

export function createState(doc: string, tab: Tab, s: Settings, onUpdate: Extension): EditorState {
  const state = EditorState.create({
    doc,
    extensions: [
      gutter.of(gutterExtension(tab, s)),
      wrapping.of(wrapExtension(tab, s)),
      language.of([]),
      history(),
      // Hace visibles los caracteres que pueden disfrazar el código (Trojan Source).
      highlightSpecialChars({ addSpecialChars: /[\u202a-\u202c\u2060\u2068]/g }),
      EditorState.phrases.of({ "Control character": "Carácter de control" }),
      drawSelection(),
      dropCursor(),
      EditorState.allowMultipleSelections.of(true),
      indentOnInput(),
      bracketMatching(),
      rectangularSelection(),
      crosshairCursor(),
      highlightActiveLine(),
      isLarge(tab) ? [] : highlightSelectionMatches(),
      // La barra de búsqueda es de React; este panel vacío solo activa el resaltado de resultados.
      search({ createPanel: () => ({ dom: document.createElement("div") }) }),
      keymap.of([indentWithTab, ...defaultKeymap, ...historyKeymap]),
      EditorView.contentAttributes.of({ "aria-label": tab.title, spellcheck: "false" }),
      editorTheme,
      onUpdate,
    ],
  });
  const cursor = Math.min(tab.cursor, state.doc.length);
  return state.update({ selection: { anchor: cursor } }).state;
}
