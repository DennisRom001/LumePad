import {
  closeSearchPanel, findNext, findPrevious, openSearchPanel, replaceAll, replaceNext, SearchQuery, setSearchQuery,
} from "@codemirror/search";
import type { EditorView } from "@codemirror/view";
import { ArrowDown, ArrowUp, CaseSensitive, ChevronRight, Regex, Replace, ReplaceAll, X } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { create } from "zustand";
import { getView, publishPosition } from "../editor/documents";
import { openFind, useUi } from "../store/ui";
import { cx, IconButton } from "./ui/controls";

/** La búsqueda se conserva al cambiar de pestaña. */
const useQuery = create(() => ({ search: "", replace: "", caseSensitive: false, regexp: false }));

const COUNT_LIMIT = 999;
const COUNT_MAX_DOC = 2_000_000;

function count(view: EditorView, query: SearchQuery): string {
  if (!query.search) return "";
  if (!query.valid) return "Regex no válida";
  if (view.state.doc.length > COUNT_MAX_DOC) return "";
  const { from, to } = view.state.selection.main;
  const cursor = query.getCursor(view.state);
  let total = 0;
  let current = 0;
  for (let m = cursor.next(); !m.done; m = cursor.next()) {
    if (++total > COUNT_LIMIT) return `${COUNT_LIMIT}+`;
    if (m.value.from === from && m.value.to === to) current = total;
  }
  if (!total) return "Sin resultados";
  return current ? `${current} de ${total}` : `${total}`;
}

export function FindBar({ tabId, request }: { tabId: string; request: { replace: boolean; nonce: number } }) {
  const q = useQuery();
  const input = useRef<HTMLInputElement>(null);
  const [info, setInfo] = useState("");
  const position = useUi((s) => s.position);
  const query = new SearchQuery({ ...q, literal: !q.regexp });

  // Abrir (o volver a pulsar el atajo): enfoca y toma la selección como búsqueda.
  useEffect(() => {
    const view = getView(tabId);
    if (!view) return;
    openSearchPanel(view);
    const { from, to } = view.state.selection.main;
    const text = to - from <= 200 ? view.state.sliceDoc(from, to) : "";
    if (text && !text.includes("\n")) useQuery.setState({ search: text });
    input.current?.focus();
    requestAnimationFrame(() => input.current?.select());
  }, [tabId, request.nonce]);

  useEffect(() => {
    const view = getView(tabId);
    if (!view) return;
    view.dispatch({ effects: setSearchQuery.of(query) });
    setInfo(count(view, query));
  }, [tabId, request.nonce, q]);

  useEffect(() => {
    const timer = setTimeout(() => {
      const view = getView(tabId);
      if (view) setInfo(count(view, query));
    }, 120);
    return () => clearTimeout(timer);
  }, [position, q]);

  useEffect(
    () => () => {
      const view = getView(tabId);
      if (view) closeSearchPanel(view);
    },
    [tabId],
  );

  const run = (command: (view: EditorView) => boolean) => {
    const view = getView(tabId);
    if (!view || !query.valid) return;
    command(view);
    publishPosition(view.state);
  };
  const close = () => {
    useUi.setState({ find: null });
    getView(tabId)?.focus();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      close();
    } else if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
      e.preventDefault();
      if (e.target !== input.current) run(replaceNext);
      else run(e.shiftKey ? findPrevious : findNext);
    }
  };

  const field = "h-8 w-full rounded-lg border border-line bg-surface px-2.5 text-[13px] select-text placeholder:text-muted";
  const failed = info === "Sin resultados" || info === "Regex no válida";

  return (
    <div
      role="search"
      onKeyDown={onKeyDown}
      className="anim-pop absolute right-3 top-3 z-10 flex max-w-[calc(100%-24px)] items-start gap-1 rounded-xl border border-line bg-card p-1.5 shadow-(--shadow-lg)"
    >
      <IconButton
        icon={ChevronRight}
        label={request.replace ? "Ocultar reemplazar" : "Mostrar reemplazar"}
        aria-expanded={request.replace}
        className={cx("w-6 text-muted transition-transform", request.replace && "rotate-90")}
        onClick={() => openFind(!request.replace)}
      />
      <div className="grid w-52 min-w-24 gap-1.5">
        <input
          ref={input}
          value={q.search}
          onChange={(e) => useQuery.setState({ search: e.target.value })}
          placeholder="Buscar…"
          aria-label="Buscar"
          aria-invalid={failed}
          spellCheck={false}
          className={cx(field, failed && "border-danger")}
        />
        {request.replace && (
          <input
            value={q.replace}
            onChange={(e) => useQuery.setState({ replace: e.target.value })}
            placeholder="Reemplazar…"
            aria-label="Reemplazar con"
            spellCheck={false}
            className={field}
          />
        )}
        <p role="status" className={cx("min-h-4 px-1 text-[11.5px] leading-4", failed ? "text-danger" : "text-muted")}>
          {info}
        </p>
      </div>
      <div className="grid gap-1.5">
        <div className="flex">
          <IconButton icon={ArrowUp} label="Anterior (Shift+Enter)" onClick={() => run(findPrevious)} />
          <IconButton icon={ArrowDown} label="Siguiente (Enter)" onClick={() => run(findNext)} />
          <IconButton
            icon={CaseSensitive}
            label="Distinguir mayúsculas"
            active={q.caseSensitive}
            onClick={() => useQuery.setState({ caseSensitive: !q.caseSensitive })}
          />
          <IconButton icon={Regex} label="Expresión regular" active={q.regexp} onClick={() => useQuery.setState({ regexp: !q.regexp })} />
          <IconButton icon={X} label="Cerrar (Esc)" onClick={close} />
        </div>
        {request.replace && (
          <div className="flex">
            <IconButton icon={Replace} label="Reemplazar (Enter)" onClick={() => run(replaceNext)} />
            <IconButton icon={ReplaceAll} label="Reemplazar todo" onClick={() => run(replaceAll)} />
          </div>
        )}
      </div>
    </div>
  );
}
