import { getDoc } from "../editor/documents";
import { useTabs, untitledTab, type Side, type Tab } from "../store/tabs";
import { toast } from "../store/ui";
import { inTauri, loadSession, saveSession, toIpcError, writeDraft } from "./ipc";

type SavedTab = Omit<Tab, "status" | "error">;

export interface SessionData {
  version: 1;
  tabs: SavedTab[];
  left: string | null;
  right: string | null;
  split: boolean;
  focused: Side;
}

const DELAY = 800;
const DELAY_LARGE = 4000;
const LARGE = 5_000_000;

let enabled = false;
let failed = false;
let timer: ReturnType<typeof setTimeout> | undefined;
let queue: Promise<void> = Promise.resolve();
const changed = new Set<string>();

/** false cuando los borradores no se están guardando y cerrar perdería texto. */
export const sessionIsSafe = () => enabled && !failed;

/** Con `id`, el texto de esa pestaña también debe escribirse. */
export function scheduleSave(id?: string) {
  if (id) changed.add(id);
  if (!enabled) return;
  clearTimeout(timer);
  const large = [...changed].some((c) => (getDoc(c)?.state.doc.length ?? 0) > LARGE);
  timer = setTimeout(flushSession, large ? DELAY_LARGE : DELAY);
}

/** Escribe lo pendiente ya mismo. Las escrituras se encadenan para que nunca se crucen. */
export function flushSession(): Promise<void> {
  clearTimeout(timer);
  if (enabled) queue = queue.then(write);
  return queue;
}

async function write() {
  const s = useTabs.getState();
  const ids = [...changed];
  changed.clear();
  try {
    // Primero los borradores: el índice nunca apunta a un texto que no existe.
    for (const id of ids) {
      const doc = getDoc(id);
      if (doc && s.tabs.find((t) => t.id === id)?.dirty) await writeDraft(id, doc.state.doc.toString());
    }
    await saveSession(serialize(s), s.tabs.filter((t) => t.dirty).map((t) => t.id));
    failed = false;
  } catch (e) {
    ids.forEach((id) => changed.add(id));
    if (!failed) toast(`No se pudo guardar la sesión: ${toIpcError(e).message}`, true);
    failed = true;
  }
}

export function serialize(s: Pick<SessionData, "left" | "right" | "split" | "focused"> & { tabs: Tab[] }): SessionData {
  return {
    version: 1,
    tabs: s.tabs.map(({ status: _status, error: _error, ...tab }) => ({
      ...tab,
      cursor: getDoc(tab.id)?.state.selection.main.head ?? tab.cursor,
    })),
    left: s.left,
    right: s.right,
    split: s.split,
    focused: s.focused,
  };
}

/** Convierte lo leído del disco en un estado válido aunque falten datos o haya referencias rotas. */
export function restore(data: SessionData | { recovered: string[] } | null) {
  let tabs: Tab[] = [];
  if (data && "recovered" in data) {
    for (const id of data.recovered) tabs.push({ ...untitledTab(tabs, id), dirty: true });
  } else if (data && Array.isArray(data.tabs)) {
    tabs = data.tabs
      .filter((t) => t && typeof t.id === "string" && typeof t.title === "string")
      .map((t) => ({ ...untitledTab([], t.id), ...t }));
  }
  if (!tabs.length) tabs = [untitledTab([])];

  const layout = data && "tabs" in data ? data : null;
  const known = (id: string | null | undefined) => (tabs.some((t) => t.id === id) ? id! : null);
  const right = layout?.split ? known(layout.right) : null;
  const left = known(layout?.left) ?? tabs.find((t) => t.id !== right)?.id ?? tabs[0]!.id;
  const split = !!right && right !== left;
  return {
    tabs, left, right: split ? right : null, split,
    focused: (split && layout?.focused === "right" ? "right" : "left") as Side,
  };
}

export async function startSession() {
  try {
    useTabs.setState(restore(inTauri ? await loadSession() : null));
    enabled = inTauri;
  } catch (e) {
    // Sin poder leer la sesión anterior no se escribe encima de ella.
    useTabs.setState(restore(null));
    toast(`No se pudo leer la sesión; no se guardarán borradores: ${toIpcError(e).message}`, true);
  }
  useTabs.subscribe((now, before) => {
    if (now !== before) scheduleSave();
  });
  // Cubre los cierres que no avisan, como Cmd+Q o apagar el equipo.
  window.addEventListener("blur", () => void flushSession());
}
