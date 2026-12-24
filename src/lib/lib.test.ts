import { describe as group, expect, it } from "vitest";
import { untitledTab, useTabs } from "../store/tabs";
import { ask, useUi } from "../store/ui";
import { detectLanguage, familyOf } from "./file-types";
import { formatJson } from "./json-format";
import { restore, serialize } from "./session";
import { describe, matches } from "./shortcuts";

group("formatJson", () => {
  it("indenta sin alterar números largos ni claves repetidas", () => {
    expect(formatJson('{"id":9007199254740993,"a":1.0,"a":[],"b":[1,{"c":"x, {y}: \\"z\\""}]}')).toBe(
      '{\n  "id": 9007199254740993,\n  "a": 1.0,\n  "a": [],\n  "b": [\n    1,\n    {\n      "c": "x, {y}: \\"z\\""\n    }\n  ]\n}',
    );
  });
  it("es estable y conserva el salto final", () => {
    const once = formatJson('[ true , null ,{ } ]\n');
    expect(once).toBe("[\n  true,\n  null,\n  {}\n]\n");
    expect(formatJson(once)).toBe(once);
  });
  it("rechaza JSON no válido", () => expect(() => formatJson("{a:1}")).toThrow(SyntaxError));
});

group("detectLanguage", () => {
  it.each([
    ["notas.TXT", "text"], ["LEEME", "text"], ["a.yaml", "data"], ["a.toml", "data"],
    ["app.ts", "code"], ["x.py", "code"], ["server.log", "log"], ["run.sh", "log"],
  ])("%s → %s", (name, family) => expect(familyOf(detectLanguage(name))).toBe(family));
});

group("atajos", () => {
  const press = (key: string, mods = {}) => ({ key, code: "", ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...mods });
  it("Mod es Ctrl o Cmd según el sistema", () => {
    expect(matches(press("s", { ctrlKey: true }), "Mod-S", false)).toBe(true);
    expect(matches(press("s", { ctrlKey: true }), "Mod-S", true)).toBe(false);
    expect(matches(press("s", { metaKey: true }), "Mod-S", true)).toBe(true);
    expect(matches(press("S", { ctrlKey: true, shiftKey: true }), "Mod-S", false)).toBe(false);
  });
  it("admite el guion como tecla", () => {
    expect(matches(press("-", { ctrlKey: true }), "Mod--", false)).toBe(true);
    expect(describe("Mod-Shift-S", false)).toBe("Ctrl+Shift+S");
    expect(describe("Mod--", true)).toBe("⌘-");
  });
});

group("sesión", () => {
  it("vuelve igual tras guardar y restaurar", () => {
    const a = { ...untitledTab([], "a"), dirty: true, cursor: 7 };
    const b = { ...untitledTab([a], "b") };
    const saved = serialize({ tabs: [a, b], left: "a", right: "b", split: true, focused: "right" });
    expect(restore(JSON.parse(JSON.stringify(saved)))).toEqual({ tabs: [a, b], left: "a", right: "b", split: true, focused: "right" });
  });
  it("tolera referencias rotas y sesión vacía", () => {
    expect(restore(null).tabs).toHaveLength(1);
    const r = restore({ version: 1, tabs: [untitledTab([], "a")], left: "x", right: "y", split: true, focused: "right" });
    expect(r).toMatchObject({ left: "a", right: null, split: false, focused: "left" });
  });
  it("recupera borradores sueltos con nombres distintos", () => {
    const r = restore({ recovered: ["a", "b"] });
    expect(r.tabs.map((t) => [t.title, t.dirty])).toEqual([["Sin título 1", true], ["Sin título 2", true]]);
  });
});

group("pestañas", () => {
  const setup = () => {
    const tabs = ["a", "b", "c"].map((id) => untitledTab([], id));
    useTabs.setState({ tabs, left: "a", right: "b", split: true, focused: "right" });
    return useTabs.getState();
  };
  it("nunca muestra la misma pestaña en los dos lados", () => {
    setup().activate("a");
    expect(useTabs.getState()).toMatchObject({ left: "a", right: "b", focused: "left" });
    setup().remove("b");
    expect(useTabs.getState()).toMatchObject({ left: "a", right: "c" });
    useTabs.getState().remove("a");
    expect(useTabs.getState()).toMatchObject({ left: "c", right: null, split: false });
  });
  it("cerrar la última deja una en blanco activa", () => {
    useTabs.setState({ tabs: [untitledTab([], "a")], left: "a", right: null, split: false, focused: "left" });
    useTabs.getState().remove("a");
    const s = useTabs.getState();
    expect(s.tabs).toHaveLength(1);
    expect(s.left).toBe(s.tabs[0]!.id);
  });
});

group("ask", () => {
  const choice = { title: "", body: "", actions: [] };
  it("una pregunta nueva cancela la anterior y no la deja esperando", async () => {
    const first = ask(choice);
    const second = ask(choice);
    await expect(first).resolves.toBe("cancel");
    useUi.getState().choice!.resolve("ok");
    await expect(second).resolves.toBe("ok");
    expect(useUi.getState().choice).toBeNull();
  });
});
