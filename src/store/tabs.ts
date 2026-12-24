import { create } from "zustand";
import { detectLanguage, type LangId } from "../lib/file-types";
import type { Encoding, Eol, FileInfo } from "../lib/ipc";

export type Side = "left" | "right";

export interface Tab {
  id: string;
  title: string;
  path: string | null;
  key: string | null;
  lang: LangId;
  encoding: Encoding;
  eol: Eol;
  stamp: string | null;
  mixedEol: boolean;
  size: number;
  /** null: usa la preferencia según el tipo de archivo. */
  wrap: boolean | null;
  dirty: boolean;
  cursor: number;
  /** El texto solo se carga cuando la pestaña se muestra por primera vez. */
  status: "idle" | "loading" | "ready" | "error";
  error?: string;
}

interface TabsState {
  tabs: Tab[];
  left: string | null;
  right: string | null;
  split: boolean;
  focused: Side;
  add: (tab: Tab) => void;
  update: (id: string, patch: Partial<Tab>) => void;
  remove: (id: string) => void;
  activate: (id: string) => void;
  focus: (side: Side) => void;
  toggleSplit: () => void;
}

const defaultEol: Eol = typeof navigator !== "undefined" && /Windows/.test(navigator.userAgent) ? "crlf" : "lf";

export function untitledTab(existing: Tab[], id: string = crypto.randomUUID()): Tab {
  const used = new Set(existing.map((t) => t.title));
  let n = 1;
  while (used.has(`Sin título ${n}`)) n++;
  return {
    id, title: `Sin título ${n}`, path: null, key: null, lang: "text", encoding: "utf-8", eol: defaultEol,
    stamp: null, mixedEol: false, size: 0, wrap: null, dirty: false, cursor: 0, status: "idle",
  };
}

export const fileTab = (info: FileInfo): Tab => ({
  ...untitledTab([]), ...fromInfo(info), lang: detectLanguage(info.name),
});

export const fromInfo = (i: FileInfo) => ({
  // Un nombre con controles bidireccionales podría aparentar otra extensión.
  title: i.name.replace(/[\u202a-\u202e\u2066-\u2069\u200e\u200f\u061c]/g, "\ufffd"),
  path: i.path, key: i.key, encoding: i.encoding, eol: i.eol, stamp: i.stamp, mixedEol: i.mixedEol, size: i.size,
});

export const useTabs = create<TabsState>()((set) => ({
  tabs: [],
  left: null,
  right: null,
  split: false,
  focused: "left",

  add: (tab) => set((s) => ({ tabs: [...s.tabs, tab], [s.focused]: tab.id })),

  update: (id, patch) => set((s) => ({ tabs: s.tabs.map((t) => (t.id === id ? { ...t, ...patch } : t)) })),

  remove: (id) =>
    set((s) => {
      const index = s.tabs.findIndex((t) => t.id === id);
      if (index < 0) return s;
      let tabs = s.tabs.filter((t) => t.id !== id);
      if (!tabs.length) tabs = [untitledTab([])];
      if (s.left !== id && s.right !== id) return { tabs };

      const side: Side = s.left === id ? "left" : "right";
      const other = side === "left" ? s.right : s.left;
      const free = tabs.filter((t) => !s.split || t.id !== other);
      if (free.length) return { tabs, [side]: (tabs.slice(index).find((t) => free.includes(t)) ?? free.at(-1)!).id };
      // No queda otra pestaña para este lado: se cierra la vista dividida.
      return { tabs, left: other, right: null, split: false, focused: "left" };
    }),

  activate: (id) =>
    set((s) => {
      if (s.left === id) return { focused: "left" };
      if (s.split && s.right === id) return { focused: "right" };
      return { [s.focused]: id };
    }),

  focus: (side) => set((s) => (s.focused === side ? s : { focused: side })),

  toggleSplit: () =>
    set((s) => {
      if (s.split) return { split: false, left: s[s.focused], right: null, focused: "left" };
      const index = s.tabs.findIndex((t) => t.id === s.left);
      const next = s.tabs[index + 1] ?? s.tabs[index - 1];
      if (next) return { split: true, right: next.id };
      const blank = untitledTab(s.tabs);
      return { split: true, tabs: [...s.tabs, blank], right: blank.id };
    }),
}));

export const activeTab = (s: TabsState = useTabs.getState()) => s.tabs.find((t) => t.id === s[s.focused]);
export const getTab = (id: string) => useTabs.getState().tabs.find((t) => t.id === id);
