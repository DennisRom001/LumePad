import { EditorView } from "@codemirror/view";
import { useEffect, useLayoutEffect, useRef } from "react";
import { familyOf } from "../lib/file-types";
import { useSettings } from "../store/settings";
import { useTabs, type Side, type Tab } from "../store/tabs";
import { getDoc, publishPosition } from "./documents";
import { isLarge, language, viewOptions } from "./extensions";
import { loadLanguage } from "./languages";

/** Una vista por panel visible. Las pestañas ocultas solo conservan su estado, sin DOM. */
export function CodeEditor({ tab, side }: { tab: Tab; side: Side }) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null);
  const settings = useSettings();
  const focused = useTabs((s) => s.focused === side);

  useLayoutEffect(() => {
    const doc = getDoc(tab.id)!;
    const v = new EditorView({ state: doc.state, parent: host.current!, scrollTo: doc.scroll });
    if (!doc.scroll) v.dispatch({ effects: EditorView.scrollIntoView(v.state.selection.main.head, { y: "center" }) });
    doc.view = v;
    view.current = v;
    return () => {
      doc.scroll = v.scrollSnapshot();
      doc.view = undefined;
      v.destroy();
    };
  }, [tab.id]);

  useEffect(() => {
    if (!focused) return;
    const v = view.current!;
    if (!document.querySelector("dialog[open]") && !v.hasFocus) v.focus();
    publishPosition(v.state);
  }, [focused, tab.id]);

  useEffect(() => {
    view.current!.dispatch({ effects: viewOptions(tab, settings) });
  }, [tab.id, tab.lang, tab.wrap, settings.textLineNumbers, settings.wrapText, settings.wrapCode]);

  const large = isLarge(tab);
  useEffect(() => {
    let stale = false;
    const v = view.current!;
    void (large ? Promise.resolve([]) : loadLanguage(tab.lang, tab.title)).then((ext) => {
      if (!stale && language.get(v.state) !== ext) v.dispatch({ effects: language.reconfigure(ext) });
    });
    return () => void (stale = true);
  }, [tab.id, tab.lang, tab.title, large]);

  return (
    <div
      ref={host}
      className={`editor-host h-full min-h-0 ${familyOf(tab.lang) === "text" ? "is-prose" : "is-code"}`}
      style={{ "--editor-size": `${settings.fontSize}px` } as React.CSSProperties}
    />
  );
}
