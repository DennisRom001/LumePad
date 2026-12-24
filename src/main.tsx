import { createRoot } from "react-dom/client";
import { App } from "./App";
import { connectDesktop } from "./lib/desktop";
import { inTauri } from "./lib/ipc";
import { startSession } from "./lib/session";
import { checkOnStartup } from "./lib/updater";
import "./styles/globals.css";

await startSession();
createRoot(document.getElementById("root")!).render(<App />);
if (inTauri) await connectDesktop();
checkOnStartup();
