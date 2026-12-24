import { Columns2, Plus, Settings, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { closeTab, newTab } from "../lib/actions";
import { familyOf } from "../lib/file-types";
import { describe } from "../lib/shortcuts";
import { useSettings } from "../store/settings";
import { useTabs, type Tab } from "../store/tabs";
import { useUi } from "../store/ui";
import { FamilyIcon } from "./FamilyIcon";
import { cx, IconButton } from "./ui/controls";

export function Dock() {
  const position = useSettings((s) => s.dock);
  const tabs = useTabs((s) => s.tabs);
  const active = useTabs((s) => s[s.focused]);
  const split = useTabs((s) => s.split);
  const other = useTabs((s) => (s.split ? (s.focused === "left" ? s.right : s.left) : null));
  const vertical = position === "left" || position === "right";

  return (
    <nav
      aria-label="Pestañas"
      className={cx(
        "flex min-h-0 min-w-0 gap-1.5 rounded-2xl border border-line bg-card p-1.5 shadow-(--shadow)",
        vertical ? "w-48 flex-col self-stretch" : "max-w-full items-center self-center",
      )}
    >
      <ul className={cx("thin-scroll flex min-h-0 min-w-0 gap-1.5", vertical ? "flex-1 flex-col overflow-y-auto" : "overflow-x-auto")}>
        {tabs.map((t) => (
          <DockTab key={t.id} tab={t} active={t.id === active} visible={t.id === other} vertical={vertical} />
        ))}
      </ul>
      <div className={cx("flex shrink-0 items-center gap-0.5 text-muted", vertical && "justify-between border-t border-line pt-1.5")}>
        <IconButton icon={Plus} label={`Nueva pestaña (${describe("Mod-N")})`} onClick={newTab} />
        <IconButton
          icon={Columns2}
          label={`Vista dividida (${describe("Mod-\\")})`}
          active={split}
          onClick={() => useTabs.getState().toggleSplit()}
        />
        <IconButton icon={Settings} label={`Ajustes (${describe("Mod-,")})`} onClick={() => useUi.setState({ settings: true })} />
      </div>
    </nav>
  );
}

function DockTab({ tab, active, visible, vertical }: { tab: Tab; active: boolean; visible: boolean; vertical: boolean }) {
  const ref = useRef<HTMLLIElement>(null);
  const family = familyOf(tab.lang);

  useEffect(() => {
    if (active) ref.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [active]);

  return (
    <li
      ref={ref}
      onMouseDown={(e) => e.button === 1 && e.preventDefault()}
      onAuxClick={(e) => e.button === 1 && void closeTab(tab.id)}
      className={cx(
        "group flex h-9 shrink-0 items-center rounded-[10px] border pr-1 text-[13.5px] transition-colors",
        vertical ? "w-full" : "max-w-56",
        active ? "border-transparent bg-pill text-pill-fg" : "border-line hover:bg-surface",
        visible && "border-(--edge)",
      )}
    >
      <button
        type="button"
        title={tab.path ?? tab.title}
        aria-current={active ? "page" : undefined}
        onClick={() => useTabs.getState().activate(tab.id)}
        className="flex h-full min-w-0 flex-1 items-center gap-2 rounded-[10px] pl-2.5 pr-1"
      >
        {active ? (
          <FamilyIcon family={family} size={16} className="shrink-0" />
        ) : (
          <span className={cx(`family-${family}`, "size-2.5 shrink-0 rounded-full bg-(--head) ring-1 ring-black/15 dark:ring-white/25")} />
        )}
        <span className="truncate">{tab.title}</span>
        {tab.dirty && <span className="sr-only">(sin guardar)</span>}
      </button>
      <button
        type="button"
        aria-label={`Cerrar ${tab.title}`}
        title={tab.dirty ? "Sin guardar · Cerrar" : "Cerrar"}
        onClick={() => void closeTab(tab.id)}
        className="grid size-6 shrink-0 place-items-center rounded-md hover:bg-current/12"
      >
        {tab.dirty && <span className="size-2 rounded-full bg-current group-hover:hidden group-focus-within:hidden" />}
        <X
          size={14}
          aria-hidden
          className={cx(
            tab.dirty ? "hidden group-hover:block group-focus-within:block" : !active && "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100",
          )}
        />
      </button>
    </li>
  );
}
