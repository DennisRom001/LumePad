import { useEffect } from "react";
import { CommandPalette } from "./components/CommandPalette";
import { Dock } from "./components/Dock";
import { EditorCard } from "./components/EditorCard";
import { ChoiceDialog, DropOverlay, Toast } from "./components/Overlays";
import { SettingsPanel } from "./components/SettingsPanel";
import { StatusBar } from "./components/StatusBar";
import { COMMANDS } from "./lib/commands";
import { matches } from "./lib/shortcuts";
import { useSettings, type DockPosition } from "./store/settings";
import { useTabs } from "./store/tabs";
import { useUi } from "./store/ui";

const LAYOUT: Record<DockPosition, string> = {
  top: "flex-col", bottom: "flex-col-reverse", left: "flex-row", right: "flex-row-reverse",
};

function onKeyDown(e: KeyboardEvent) {
  const command = COMMANDS.find((c) => c.keys?.some((k) => matches(e, k)));
  if (!command) return;
  e.preventDefault();
  e.stopPropagation();
  // Con un diálogo abierto los atajos no actúan sobre lo que hay detrás.
  if (!document.querySelector("dialog[open]")) void command.run();
}

function useTheme() {
  const theme = useSettings((s) => s.theme);
  useEffect(() => {
    const system = matchMedia("(prefers-color-scheme: dark)");
    const apply = () =>
      document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && system.matches));
    apply();
    system.addEventListener("change", apply);
    return () => system.removeEventListener("change", apply);
  }, [theme]);
}

export function App() {
  const dock = useSettings((s) => s.dock);
  const split = useTabs((s) => s.split);
  const palette = useUi((s) => s.palette);
  const settings = useUi((s) => s.settings);
  useTheme();

  useEffect(() => {
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);

  return (
    <div className="flex h-full flex-col">
      <main className={`workspace-grid flex min-h-0 flex-1 gap-4 p-4 ${LAYOUT[dock]}`}>
        <Dock />
        <div className="flex min-h-0 min-w-0 flex-1 gap-4 max-md:flex-col">
          <EditorCard side="left" />
          {split && <EditorCard side="right" />}
        </div>
      </main>
      <StatusBar />
      {palette && <CommandPalette />}
      {settings && <SettingsPanel />}
      <ChoiceDialog />
      <DropOverlay />
      <Toast />
    </div>
  );
}
