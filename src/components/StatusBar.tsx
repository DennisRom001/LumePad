import type { ReactNode } from "react";
import { wrapsLines } from "../editor/extensions";
import { formatActive, setLanguage, toggleEol, toggleWrap } from "../lib/actions";
import { LANGUAGES, type LangId } from "../lib/file-types";
import { useUpdater } from "../lib/updater";
import { useSettings } from "../store/settings";
import { activeTab, useTabs } from "../store/tabs";
import { useUi } from "../store/ui";

const ENCODINGS = {
  "utf-8": "UTF-8", "utf-8-bom": "UTF-8 BOM", "utf-16le": "UTF-16 LE", "utf-16be": "UTF-16 BE", "windows-1252": "Windows-1252",
};

const button = "h-full px-3 hover:bg-current/8 focus-visible:-outline-offset-2";

function Item({ title, onClick, children }: { title: string; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" title={title} onClick={onClick} className={button}>
      {children}
    </button>
  );
}

export function StatusBar() {
  const tab = useTabs(activeTab);
  const settings = useSettings();
  const { line, col, selected } = useUi((s) => s.position);
  const update = useUpdater((s) => s.update);
  if (!tab) return null;

  return (
    <footer className="flex h-8 shrink-0 items-center justify-end divide-x divide-line overflow-hidden whitespace-nowrap border-t border-line bg-bar text-[12px] *:shrink-0">
      <span className="px-3 tabular-nums">
        Ln {line}, Col {col}
        {selected > 0 && ` (${selected} sel.)`}
      </span>
      <span className="px-3" title="Codificación">{ENCODINGS[tab.encoding]}</span>
      <Item title="Cambiar fin de línea" onClick={toggleEol}>{tab.eol.toUpperCase()}</Item>
      {tab.lang === "json" && <Item title="Formatear JSON" onClick={formatActive}>Formatear</Item>}
      <select
        aria-label="Lenguaje"
        title="Lenguaje"
        value={tab.lang}
        onChange={(e) => setLanguage(tab.id, e.target.value as LangId)}
        className={`${button} bg-bar`}
      >
        {Object.entries(LANGUAGES).map(([id, l]) => (
          <option key={id} value={id}>{l.label}</option>
        ))}
      </select>
      <Item title="Alternar ajuste de línea" onClick={toggleWrap}>Ajuste de línea: {wrapsLines(tab, settings) ? "Sí" : "No"}</Item>
      {update && (
        <Item title="Ver la actualización en Ajustes" onClick={() => useUi.setState({ settings: true })}>
          <span className="font-medium text-accent-ink">Actualizar a v{update.version}</span>
        </Item>
      )}
      <span className="px-3 text-muted max-md:hidden">Lume Pad v{__APP_VERSION__}</span>
    </footer>
  );
}
