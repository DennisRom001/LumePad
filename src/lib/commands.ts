import { activeTab, useTabs } from "../store/tabs";
import { useSettings, zoom, type DockPosition } from "../store/settings";
import { openFind, useUi } from "../store/ui";
import * as actions from "./actions";
import { isMac } from "./shortcuts";

export interface Command {
  id: string;
  label: string;
  /** El primero es el que se muestra; los demás son alternativas. */
  keys?: string[];
  run: () => unknown;
  hidden?: boolean;
}

const withActive = (fn: (id: string) => unknown) => () => {
  const tab = activeTab();
  if (tab) return fn(tab.id);
};
const dock = (position: DockPosition, label: string): Command => ({
  id: `dock-${position}`, label: `Pestañas: ${label}`, run: () => useSettings.getState().set({ dock: position }),
});

/** Única lista de comandos: la usan la paleta y los atajos de teclado. */
export const COMMANDS: Command[] = [
  { id: "new", label: "Nueva pestaña", keys: ["Mod-N", "Mod-T"], run: actions.newTab },
  { id: "open", label: "Abrir archivo…", keys: ["Mod-O"], run: actions.openDialog },
  { id: "save", label: "Guardar", keys: ["Mod-S"], run: withActive((id) => actions.saveTab(id)) },
  { id: "save-as", label: "Guardar como…", keys: ["Mod-Shift-S"], run: withActive((id) => actions.saveTab(id, true)) },
  { id: "close", label: "Cerrar pestaña", keys: ["Mod-W"], run: withActive(actions.closeTab) },
  { id: "format-json", label: "Formatear JSON", keys: ["Alt-Shift-F"], run: actions.formatActive },
  { id: "find", label: "Buscar", keys: ["Mod-F"], run: () => openFind(false) },
  { id: "replace", label: "Buscar y reemplazar", keys: ["Mod-H"], run: () => openFind(true) },
  { id: "split", label: "Alternar vista dividida", keys: ["Mod-\\"], run: () => useTabs.getState().toggleSplit() },
  { id: "wrap", label: "Alternar ajuste de línea", keys: ["Alt-Z"], run: actions.toggleWrap },
  { id: "eol", label: "Cambiar fin de línea (LF / CRLF)", run: actions.toggleEol },
  { id: "reload", label: "Recargar desde disco", run: withActive(actions.reloadTab) },
  { id: "next", label: "Pestaña siguiente", keys: ["Ctrl-Tab"], run: () => actions.cycleTab(1) },
  { id: "prev", label: "Pestaña anterior", keys: ["Ctrl-Shift-Tab"], run: () => actions.cycleTab(-1) },
  { id: "light", label: "Tema claro", run: () => useSettings.getState().set({ theme: "light" }) },
  { id: "dark", label: "Tema oscuro", run: () => useSettings.getState().set({ theme: "dark" }) },
  { id: "system", label: "Tema del sistema", run: () => useSettings.getState().set({ theme: "system" }) },
  dock("top", "arriba"), dock("bottom", "abajo"), dock("left", "izquierda"), dock("right", "derecha"),
  { id: "zoom-in", label: "Aumentar texto", keys: ["Mod-+", "Mod-=", "Mod-Shift-+"], run: () => zoom(1) },
  { id: "zoom-out", label: "Reducir texto", keys: ["Mod--"], run: () => zoom(-1) },
  { id: "zoom-reset", label: "Tamaño de texto normal", keys: ["Mod-0"], run: () => zoom(0) },
  { id: "settings", label: "Ajustes", keys: ["Mod-,"], run: () => useUi.setState({ settings: true }) },
  { id: "palette", label: "Paleta de comandos", keys: ["Mod-K", ...(isMac ? [] : ["Mod-Shift-P"])], run: () => useUi.setState({ palette: true }), hidden: true },
  // Recargar la vista web no tiene sentido en un editor.
  { id: "noop", label: "", keys: ["Mod-R", "F5", "Mod-Shift-R"], run: () => {}, hidden: true },
];
