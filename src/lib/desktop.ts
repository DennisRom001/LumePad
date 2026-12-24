import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { activeTab, useTabs } from "../store/tabs";
import { ask, useUi } from "../store/ui";
import { openPaths } from "./actions";
import { takePendingFiles } from "./ipc";
import { flushSession, sessionIsSafe } from "./session";

/** Conecta la interfaz con la ventana nativa: archivos del sistema, arrastre, título y cierre. */
export async function connectDesktop() {
  const appWindow = getCurrentWindow();

  const setTitle = () => {
    const tab = activeTab();
    void appWindow.setTitle(tab ? `${tab.dirty ? "• " : ""}${tab.title} — Lume Pad` : "Lume Pad");
  };
  setTitle();
  useTabs.subscribe((now, before) => {
    const a = activeTab(now);
    const b = activeTab(before);
    if (a?.title !== b?.title || a?.dirty !== b?.dirty) setTitle();
  });

  await appWindow.onCloseRequested(async (event) => {
    await flushSession();
    if (sessionIsSafe() || !useTabs.getState().tabs.some((t) => t.dirty)) return;
    event.preventDefault();
    const answer = await ask({
      title: "¿Cerrar y perder los cambios?",
      body: "No se pudieron guardar los borradores. Guarda tus archivos antes de salir.",
      actions: [{ id: "close", label: "Cerrar sin guardar", danger: true }],
    });
    if (answer === "close") await appWindow.destroy();
  });

  await getCurrentWebview().onDragDropEvent(({ payload }) => {
    if (payload.type === "enter") useUi.setState({ dropping: payload.paths.length > 0 });
    else if (payload.type === "leave") useUi.setState({ dropping: false });
    else if (payload.type === "drop") {
      useUi.setState({ dropping: false });
      void openPaths(payload.paths);
    }
  });

  const openPending = async () => openPaths(await takePendingFiles());
  await listen("open-files", openPending);
  await openPending();
}
