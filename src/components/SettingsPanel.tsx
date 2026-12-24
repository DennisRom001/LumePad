import { Minus, Plus, X } from "lucide-react";
import { getVersion } from "@tauri-apps/api/app";
import { useEffect, useState, type ReactNode } from "react";
import { inTauri } from "../lib/ipc";
import { checkForUpdates, installUpdate, useUpdater } from "../lib/updater";
import { MAX_FONT, MIN_FONT, useSettings, zoom } from "../store/settings";
import { useUi } from "../store/ui";
import { cx, IconButton, Segmented, Switch } from "./ui/controls";
import { Modal } from "./ui/Modal";

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2 border-t border-line py-3 first:border-t-0">
      <div>
        <div className="text-[14px]">{label}</div>
        {hint && <div className="text-[12px] text-muted">{hint}</div>}
      </div>
      {children}
    </div>
  );
}

function UpdateRows() {
  const { phase, update, percent, error } = useUpdater();
  const { checkUpdates, set } = useSettings();
  const [version, setVersion] = useState("");
  useEffect(() => void getVersion().then(setVersion), []);

  const busy = phase === "checking" || phase === "installing";
  const status = {
    idle: "",
    checking: "Buscando actualizaciones…",
    latest: "Estás en la última versión",
    available: `Nueva versión disponible: v${update?.version}`,
    installing: percent === null ? "Descargando…" : percent < 100 ? `Descargando… ${percent} %` : "Instalando…",
    error,
  }[phase];

  return (
    <>
      <Row label="Lume Pad" hint={version && `Versión ${version}`}>
        <button
          type="button"
          disabled={busy}
          onClick={() => void (update ? installUpdate() : checkForUpdates())}
          className={cx(
            "rounded-lg px-3.5 py-1.5 text-[13px] font-medium transition-colors disabled:opacity-50",
            update ? "bg-pill text-pill-fg" : "bg-surface-2 hover:bg-line",
          )}
        >
          {update ? "Instalar y reiniciar" : "Buscar actualizaciones"}
        </button>
        <p role="status" className={cx("w-full text-[12.5px] break-words select-text empty:hidden", phase === "error" ? "text-danger" : "text-muted")}>
          {status}
        </p>
      </Row>
      <Row label="Buscar actualizaciones al abrir" hint="Consulta GitHub una vez en cada inicio">
        <Switch label="Buscar actualizaciones al abrir" checked={checkUpdates} onChange={(v) => set({ checkUpdates: v })} />
      </Row>
    </>
  );
}

export function SettingsPanel() {
  const s = useSettings();
  const close = () => useUi.setState({ settings: false });
  return (
    <Modal label="Ajustes" onClose={close} className="w-[520px]">
      <header className="flex items-center justify-between pb-1 pl-5 pr-3 pt-3">
        <h2 className="text-[16px] font-semibold">Ajustes</h2>
        <IconButton icon={X} label="Cerrar" onClick={close} />
      </header>
      <div className="px-5 pb-3">
        <Row label="Tema">
          <Segmented
            label="Tema"
            value={s.theme}
            onChange={(theme) => s.set({ theme })}
            options={[{ value: "system", label: "Sistema" }, { value: "light", label: "Claro" }, { value: "dark", label: "Oscuro" }]}
          />
        </Row>
        <Row label="Pestañas">
          <Segmented
            label="Posición de las pestañas"
            value={s.dock}
            onChange={(dock) => s.set({ dock })}
            options={[
              { value: "top", label: "Arriba" }, { value: "bottom", label: "Abajo" },
              { value: "left", label: "Izquierda" }, { value: "right", label: "Derecha" },
            ]}
          />
        </Row>
        <Row label="Tamaño del texto">
          <div className="flex items-center gap-1">
            <IconButton icon={Minus} label="Reducir" disabled={s.fontSize <= MIN_FONT} onClick={() => zoom(-1)} />
            <output className="w-12 text-center text-[13px] tabular-nums">{s.fontSize} px</output>
            <IconButton icon={Plus} label="Aumentar" disabled={s.fontSize >= MAX_FONT} onClick={() => zoom(1)} />
          </div>
        </Row>
        <Row label="Números de línea en textos" hint="En código siempre se muestran">
          <Switch label="Números de línea en textos" checked={s.textLineNumbers} onChange={(textLineNumbers) => s.set({ textLineNumbers })} />
        </Row>
        <Row label="Ajustar líneas en textos" hint=".txt y .md">
          <Switch label="Ajustar líneas en textos" checked={s.wrapText} onChange={(wrapText) => s.set({ wrapText })} />
        </Row>
        <Row label="Ajustar líneas en código y datos">
          <Switch label="Ajustar líneas en código y datos" checked={s.wrapCode} onChange={(wrapCode) => s.set({ wrapCode })} />
        </Row>
        {inTauri && <UpdateRows />}
      </div>
    </Modal>
  );
}
