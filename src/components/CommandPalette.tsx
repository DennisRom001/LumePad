import { Search } from "lucide-react";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { COMMANDS } from "../lib/commands";
import { describe } from "../lib/shortcuts";
import { useTabs } from "../store/tabs";
import { useUi } from "../store/ui";
import { cx } from "./ui/controls";
import { Modal } from "./ui/Modal";

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export function CommandPalette() {
  const [text, setText] = useState("");
  const [index, setIndex] = useState(0);
  const list = useRef<HTMLUListElement>(null);
  const tabs = useTabs((s) => s.tabs);

  const items = [
    ...COMMANDS.filter((c) => !c.hidden).map((c) => ({ id: c.id, label: c.label, hint: c.keys && describe(c.keys[0]!), run: c.run })),
    ...tabs.map((t) => ({ id: t.id, label: t.title, hint: "Ir a pestaña", run: () => useTabs.getState().activate(t.id) })),
  ].filter((i) => fold(text).split(/\s+/).every((w) => fold(i.label).includes(w)));

  useEffect(() => {
    list.current?.children[index]?.scrollIntoView({ block: "nearest" });
  }, [index]);

  const close = () => useUi.setState({ palette: false });
  const choose = (i: number) => {
    const item = items[i];
    if (!item) return;
    close();
    // Tras cerrar el diálogo, para que el foco quede donde lo ponga el comando.
    setTimeout(() => void item.run());
  };
  const onKeyDown = (e: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (step && items.length) {
      e.preventDefault();
      setIndex((index + step + items.length) % items.length);
    } else if (e.key === "Enter") {
      e.preventDefault();
      choose(index);
    }
  };

  return (
    <Modal label="Paleta de comandos" onClose={close} className="mt-[12vh] w-[540px] p-0">
      <div className="flex items-center gap-2.5 border-b border-line px-4">
        <Search size={17} aria-hidden className="shrink-0 text-muted" />
        <input
          autoFocus
          role="combobox"
          aria-expanded
          aria-controls="palette-list"
          aria-activedescendant={items[index] && `palette-${index}`}
          aria-label="Buscar comando o pestaña"
          placeholder="Buscar comando o pestaña…"
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            setIndex(0);
          }}
          onKeyDown={onKeyDown}
          spellCheck={false}
          className="h-12 flex-1 bg-transparent text-[15px] outline-none select-text placeholder:text-muted"
        />
      </div>
      <ul ref={list} id="palette-list" role="listbox" aria-label="Resultados" className="thin-scroll max-h-[46vh] overflow-y-auto p-1.5">
        {items.map((item, i) => (
          <li
            key={item.id}
            id={`palette-${i}`}
            role="option"
            aria-selected={i === index}
            onPointerMove={() => i !== index && setIndex(i)}
            onClick={() => choose(i)}
            className={cx("flex cursor-pointer items-center justify-between gap-4 rounded-lg px-3 py-2 text-[13.5px]", i === index && "bg-pill text-pill-fg")}
          >
            <span className="truncate">{item.label}</span>
            {item.hint && <span className={cx("shrink-0 text-[12px]", i !== index && "text-muted")}>{item.hint}</span>}
          </li>
        ))}
      </ul>
      {!items.length && <p className="px-4 pb-4 text-[13px] text-muted">Ningún comando coincide.</p>}
    </Modal>
  );
}
