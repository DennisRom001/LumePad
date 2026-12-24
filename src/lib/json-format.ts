/**
 * Formatea JSON cambiando solo los espacios. `JSON.parse` + `stringify` redondearía
 * números largos (9007199254740993) y descartaría claves duplicadas.
 * Lanza `SyntaxError` si el texto no es JSON válido.
 */
export function formatJson(text: string, indent = 2): string {
  JSON.parse(text);

  const out: string[] = [];
  const newline = (depth: number) => out.push("\n" + " ".repeat(depth * indent));
  let depth = 0;
  let i = 0;

  while (i < text.length) {
    const c = text[i]!;
    if (c === '"') {
      const start = i++;
      while (text[i] !== '"') i += text[i] === "\\" ? 2 : 1;
      out.push(text.slice(start, ++i));
    } else if (c === "{" || c === "[") {
      let next = i + 1;
      while (/\s/.test(text[next]!)) next++;
      if (text[next] === "}" || text[next] === "]") {
        out.push(c + text[next]);
        i = next + 1;
      } else {
        out.push(c);
        newline(++depth);
        i++;
      }
    } else if (c === "}" || c === "]") {
      newline(--depth);
      out.push(c);
      i++;
    } else if (c === ",") {
      out.push(c);
      newline(depth);
      i++;
    } else if (c === ":") {
      out.push(": ");
      i++;
    } else if (/\s/.test(c)) {
      i++;
    } else {
      const start = i;
      while (i < text.length && !/[\s,\]}]/.test(text[i]!)) i++;
      out.push(text.slice(start, i));
    }
  }
  return out.join("") + (text.endsWith("\n") ? "\n" : "");
}
