import { Braces, RotateCw, Save, WrapText } from "lucide-react";
import { useEffect } from "react";
import { CodeEditor } from "../editor/CodeEditor";
import { wrapsLines } from "../editor/extensions";
import { closeTab, formatActive, loadTab, saveTab, toggleWrap } from "../lib/actions";
import { familyOf, LANGUAGES } from "../lib/file-types";
import { describe } from "../lib/shortcuts";
import { useSettings } from "../store/settings";
import { useTabs, type Side } from "../store/tabs";
import { useUi } from "../store/ui";
import { FamilyIcon } from "./FamilyIcon";
import { FindBar } from "./FindBar";
import { IconButton } from "./ui/controls";

export function EditorCard({ side }: { side: Side }) {
  const tab = useTabs((s) => s.tabs.find((t) => t.id === s[side]));
  const focused = useTabs((s) => s.focused === side);
  const split = useTabs((s) => s.split);
  const settings = useSettings();
  const find = useUi((s) => s.find);
  const id = tab?.id;
  const status = tab?.status;

  useEffect(() => {
    if (id && status === "idle") void loadTab(id);
  }, [id, status]);

  if (!tab) return null;
  const family = familyOf(tab.lang);
  const folder = tab.path?.replace(/[\\/][^\\/]*$/, "");
  const act = (fn: () => unknown) => () => {
    useTabs.getState().focus(side);
    fn();
  };

  return (
    <section
      aria-label={tab.title}
      onFocusCapture={() => useTabs.getState().focus(side)}
      onPointerDownCapture={() => useTabs.getState().focus(side)}
      className={`family-${family} flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden rounded-2xl border border-line bg-card shadow-(--shadow)`}
    >
      <header
        className={`card-head flex h-14 shrink-0 items-center gap-3 bg-(--head) pl-4 pr-2.5 text-(--head-fg) transition-[filter] ${split && !focused ? "saturate-60" : ""}`}
      >
        <FamilyIcon family={family} size={20} className="shrink-0" />
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-[14.5px] font-semibold leading-tight">{tab.title}</h2>
          <p className="truncate text-[12px] leading-snug" title={tab.path ?? undefined}>
            {LANGUAGES[tab.lang].label} · {folder ?? "Borrador guardado en este equipo"}
          </p>
        </div>
        {tab.lang === "json" && (
          <IconButton icon={Braces} label={`Formatear JSON (${describe("Alt-Shift-F")})`} onClick={act(formatActive)} />
        )}
        <IconButton
          icon={WrapText}
          label={`Ajuste de línea (${describe("Alt-Z")})`}
          active={wrapsLines(tab, settings)}
          onClick={act(toggleWrap)}
        />
        <IconButton
          icon={Save}
          label={`Guardar (${describe("Mod-S")})`}
          disabled={!tab.dirty}
          onClick={act(() => saveTab(tab.id))}
        />
      </header>

      <div className="relative min-h-0 flex-1">
        {tab.status === "ready" && <CodeEditor key={tab.id} tab={tab} side={side} />}
        {tab.status === "ready" && find && focused && <FindBar key={tab.id} tabId={tab.id} request={find} />}
        {tab.status === "loading" && <p className="p-6 text-[13px] text-muted">Abriendo…</p>}
        {tab.status === "error" && (
          <div className="grid h-full place-content-center justify-items-center gap-1 p-6 text-center">
            <p className="font-medium">No se pudo abrir {tab.title}</p>
            <p className="text-[13px] text-muted">{tab.error}</p>
            <div className="mt-3 flex gap-2 text-[13px]">
              <button type="button" className="flex items-center gap-1.5 rounded-lg bg-pill px-3 py-1.5 font-medium text-pill-fg" onClick={() => void loadTab(tab.id)}>
                <RotateCw size={14} aria-hidden /> Reintentar
              </button>
              <button type="button" className="rounded-lg border border-line px-3 py-1.5 hover:bg-surface-2" onClick={() => void closeTab(tab.id)}>
                Cerrar pestaña
              </button>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
