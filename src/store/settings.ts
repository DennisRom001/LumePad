import { create } from "zustand";
import { persist } from "zustand/middleware";

export type DockPosition = "top" | "bottom" | "left" | "right";
export type Theme = "system" | "light" | "dark";

export interface Settings {
  theme: Theme;
  dock: DockPosition;
  fontSize: number;
  textLineNumbers: boolean;
  wrapText: boolean;
  wrapCode: boolean;
  /** Buscar actualizaciones al abrir la app. */
  checkUpdates: boolean;
}

/** Se guardan en localStorage: se leen de forma síncrona y el tema no parpadea al abrir. */
export const useSettings = create<Settings & { set: (patch: Partial<Settings>) => void }>()(
  persist(
    (set) => ({
      theme: "system",
      dock: "top",
      fontSize: 14,
      textLineNumbers: true,
      wrapText: true,
      wrapCode: false,
      checkUpdates: true,
      set: (patch) => set(patch),
    }),
    { name: "lume-pad-settings" },
  ),
);

export const MIN_FONT = 11;
export const MAX_FONT = 24;

export function zoom(delta: number) {
  const { fontSize, set } = useSettings.getState();
  set({ fontSize: delta === 0 ? 14 : Math.min(MAX_FONT, Math.max(MIN_FONT, fontSize + delta)) });
}
