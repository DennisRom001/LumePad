export type Family = "text" | "data" | "code" | "log";

export type LangId =
  | "text" | "markdown" | "json" | "yaml" | "toml" | "xml"
  | "javascript" | "typescript" | "python" | "rust" | "html" | "css"
  | "log" | "sql" | "shell";

/** La familia decide la franja de color y qué tan "de código" se comporta el editor. */
export const LANGUAGES: Record<LangId, { label: string; family: Family; ext: string[] }> = {
  text: { label: "Texto plano", family: "text", ext: ["txt"] },
  markdown: { label: "Markdown", family: "text", ext: ["md", "markdown"] },
  json: { label: "JSON", family: "data", ext: ["json", "jsonc", "webmanifest"] },
  yaml: { label: "YAML", family: "data", ext: ["yaml", "yml"] },
  toml: { label: "TOML", family: "data", ext: ["toml"] },
  xml: { label: "XML", family: "data", ext: ["xml", "svg", "xsd", "xsl"] },
  javascript: { label: "JavaScript", family: "code", ext: ["js", "jsx", "mjs", "cjs"] },
  typescript: { label: "TypeScript", family: "code", ext: ["ts", "tsx", "mts", "cts"] },
  python: { label: "Python", family: "code", ext: ["py", "pyw"] },
  rust: { label: "Rust", family: "code", ext: ["rs"] },
  html: { label: "HTML", family: "code", ext: ["html", "htm"] },
  css: { label: "CSS", family: "code", ext: ["css"] },
  log: { label: "Log", family: "log", ext: ["log"] },
  sql: { label: "SQL", family: "log", ext: ["sql"] },
  shell: { label: "Shell", family: "log", ext: ["sh", "bash", "zsh"] },
};

const BY_EXT = new Map(
  Object.entries(LANGUAGES).flatMap(([id, l]) => l.ext.map((e) => [e, id as LangId] as const)),
);

export function detectLanguage(name: string): LangId {
  const dot = name.lastIndexOf(".");
  return (dot >= 0 && BY_EXT.get(name.slice(dot + 1).toLowerCase())) || "text";
}

export const familyOf = (lang: LangId) => LANGUAGES[lang].family;
