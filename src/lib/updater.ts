import { invoke } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { create } from "zustand";
import { useSettings } from "../store/settings";
import { useTabs } from "../store/tabs";
import { inTauri } from "./ipc";
import { flushSession, sessionIsSafe } from "./session";

interface UpdaterState {
  phase: "idle" | "checking" | "latest" | "available" | "installing" | "error";
  /** Se conserva tras un fallo al instalar para poder reintentar. */
  update: Update | null;
  /** null mientras el servidor no informe del tamaño. */
  percent: number | null;
  error: string;
}

export const useUpdater = create<UpdaterState>()(() => ({ phase: "idle", update: null, percent: null, error: "" }));

const busy = () => ["checking", "installing"].includes(useUpdater.getState().phase);

/** Explica los fallos habituales y conserva siempre el error original. */
export function describeUpdateError(e: unknown): string {
  const raw = e instanceof Error ? e.message : String(e);
  const reason =
    /valid release json/i.test(raw) ? "GitHub no devolvió una versión publicada"
    : /platform/i.test(raw) ? "La versión publicada no incluye este sistema"
    : /signature|minisign|base64|public key|invalid (symbol|input|byte|padding)/i.test(raw) ? "La firma no es válida; no se instaló nada"
    : /sending request|dns|connect|timed? ?out|network/i.test(raw) ? "No se pudo conectar con GitHub"
    : "No se pudo actualizar";
  return `${reason} (${raw})`;
}

/** `silent`: la comprobación al abrir no molesta si falla o no hay nada nuevo. */
export async function checkForUpdates(silent = false) {
  if (busy()) return;
  useUpdater.setState({ phase: "checking", error: "" });
  try {
    const update = await check({ timeout: 20_000 });
    useUpdater.setState({ phase: update ? "available" : silent ? "idle" : "latest", update });
  } catch (e) {
    useUpdater.setState(silent ? { phase: "idle" } : { phase: "error", update: null, error: describeUpdateError(e) });
  }
}

/** Descarga, verifica la firma, instala y reinicia. Los borradores se guardan justo antes de salir. */
export async function installUpdate() {
  const { update } = useUpdater.getState();
  if (!update || busy()) return;
  useUpdater.setState({ phase: "installing", percent: null, error: "" });
  try {
    let total = 0;
    let received = 0;
    await update.download((event) => {
      if (event.event === "Started") total = event.data.contentLength ?? 0;
      else if (event.event === "Progress" && total) {
        received += event.data.chunkLength;
        const percent = Math.min(100, Math.floor((received / total) * 100));
        if (percent !== useUpdater.getState().percent) useUpdater.setState({ percent });
      }
    });
    await flushSession();
    if (!sessionIsSafe() && useTabs.getState().tabs.some((t) => t.dirty)) {
      useUpdater.setState({ phase: "error", error: "No se pudieron guardar los borradores. Guarda tus archivos antes de actualizar." });
      return;
    }
    // En Windows la app se cierra aquí y el instalador la vuelve a abrir.
    await update.install();
    await flushSession();
    await invoke("restart_app");
  } catch (e) {
    useUpdater.setState({ phase: "error", error: describeUpdateError(e) });
  }
}

export function checkOnStartup() {
  if (inTauri && useSettings.getState().checkUpdates) void checkForUpdates(true);
}
