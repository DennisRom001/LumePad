export const isMac = typeof navigator !== "undefined" && /Mac/.test(navigator.userAgent);

/** La tecla puede ser el propio guion: "Mod--". */
function parse(combo: string) {
  const cut = combo.lastIndexOf("-", combo.length - 2);
  return { parts: cut < 0 ? [] : combo.slice(0, cut).split("-"), key: combo.slice(cut + 1) };
}

type KeyLike = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey">;

/** `Mod` es Cmd en macOS y Ctrl en Windows y Linux. Ej.: "Mod-Shift-S", "Alt-Z", "F3". */
export function matches(e: KeyLike, combo: string, mac = isMac): boolean {
  const { parts, key } = parse(combo);
  const mod = parts.includes("Mod");
  const ctrl = parts.includes("Ctrl") || (mod && !mac);
  const meta = mod && mac;
  if (e.ctrlKey !== ctrl || e.metaKey !== meta) return false;
  if (e.shiftKey !== parts.includes("Shift") || e.altKey !== parts.includes("Alt")) return false;
  // En macOS, Alt+letra produce un símbolo: se compara la tecla física.
  return e.key.toLowerCase() === key.toLowerCase() || (key.length === 1 && e.code === `Key${key.toUpperCase()}`);
}

export function describe(combo: string, mac = isMac): string {
  const names: Record<string, string> = mac
    ? { Mod: "⌘", Shift: "⇧", Alt: "⌥", Ctrl: "⌃" }
    : { Mod: "Ctrl" };
  const { parts, key } = parse(combo);
  return [...parts, key].map((p) => names[p] ?? p).join(mac ? "" : "+");
}
