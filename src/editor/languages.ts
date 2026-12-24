import type { Extension } from "@codemirror/state";
import type { LangId } from "../lib/file-types";

const legacy = async (parser: Promise<import("@codemirror/language").StreamParser<unknown>>) => {
  const { StreamLanguage } = await import("@codemirror/language");
  return StreamLanguage.define(await parser);
};

/** Cada lenguaje es un fragmento aparte: solo ocupa memoria si se abre un archivo de ese tipo. */
const loaders: Partial<Record<LangId, () => Promise<Extension>>> = {
  markdown: () => import("@codemirror/lang-markdown").then((m) => m.markdown()),
  json: () => import("@codemirror/lang-json").then((m) => m.json()),
  yaml: () => import("@codemirror/lang-yaml").then((m) => m.yaml()),
  toml: () => legacy(import("@codemirror/legacy-modes/mode/toml").then((m) => m.toml)),
  xml: () => import("@codemirror/lang-xml").then((m) => m.xml()),
  javascript: () => import("@codemirror/lang-javascript").then((m) => m.javascript({ jsx: true })),
  typescript: () => import("@codemirror/lang-javascript").then((m) => m.javascript({ typescript: true })),
  python: () => import("@codemirror/lang-python").then((m) => m.python()),
  rust: () => import("@codemirror/lang-rust").then((m) => m.rust()),
  html: () => import("@codemirror/lang-html").then((m) => m.html()),
  css: () => import("@codemirror/lang-css").then((m) => m.css()),
  log: () => import("./log-mode").then((m) => m.logLanguage),
  sql: () => import("@codemirror/lang-sql").then((m) => m.sql()),
  shell: () => legacy(import("@codemirror/legacy-modes/mode/shell").then((m) => m.shell)),
};

const cache = new Map<string, Promise<Extension>>();

export function loadLanguage(lang: LangId, fileName: string): Promise<Extension> {
  const tsx = lang === "typescript" && /\.tsx$/i.test(fileName);
  const key = tsx ? "tsx" : lang;
  let pending = cache.get(key);
  if (!pending) {
    pending = tsx
      ? import("@codemirror/lang-javascript").then((m) => m.javascript({ typescript: true, jsx: true }))
      : (loaders[lang]?.() ?? Promise.resolve([]));
    cache.set(key, pending);
  }
  return pending;
}
