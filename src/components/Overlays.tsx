import { FileDown, X } from "lucide-react";
import { useEffect } from "react";
import { useUi } from "../store/ui";
import { cx, IconButton } from "./ui/controls";
import { Modal } from "./ui/Modal";

export function DropOverlay() {
  if (!useUi((s) => s.dropping)) return null;
  return (
    <div className="pointer-events-none fixed inset-3 z-40 grid place-content-center justify-items-center gap-2 rounded-2xl border-2 border-dashed border-accent bg-bg/85 text-accent-ink">
      <FileDown size={30} aria-hidden />
      <p className="text-[15px] font-medium">Suelta para abrir</p>
    </div>
  );
}

export function Toast() {
  const toast = useUi((s) => s.toast);
  const close = () => useUi.setState({ toast: null });
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(close, toast.error ? 9000 : 4000);
    return () => clearTimeout(timer);
  }, [toast]);

  return (
    <div role="status" className="pointer-events-none fixed inset-x-0 bottom-12 z-50 grid justify-items-center px-4">
      {toast && (
        <div
          key={toast.nonce}
          className="anim-pop pointer-events-auto flex max-w-xl items-center gap-2 rounded-xl border border-line bg-surface py-1.5 pl-4 pr-1.5 text-[13px] shadow-(--shadow-lg)"
        >
          <span className={cx("select-text", toast.error && "text-danger")}>{toast.text}</span>
          <IconButton icon={X} label="Descartar aviso" onClick={close} />
        </div>
      )}
    </div>
  );
}

export function ChoiceDialog() {
  const choice = useUi((s) => s.choice);
  if (!choice) return null;
  return (
    <Modal key={choice.nonce} label={choice.title} onClose={() => choice.resolve("cancel")} className="w-[420px] p-5">
      <h2 className="text-[16px] font-semibold break-words">{choice.title}</h2>
      <p className="mt-1.5 text-[13.5px] text-muted">{choice.body}</p>
      <div className="mt-5 flex flex-wrap justify-end gap-2 text-[13.5px]">
        <button type="button" className="rounded-lg px-3.5 py-2 hover:bg-surface-2" onClick={() => choice.resolve("cancel")}>
          Cancelar
        </button>
        {choice.actions.toReversed().map((a) => (
          <button
            key={a.id}
            type="button"
            autoFocus={a === choice.actions[0]}
            onClick={() => choice.resolve(a.id)}
            className={cx("rounded-lg px-3.5 py-2 font-medium", a.danger ? "border border-line text-danger hover:bg-surface-2" : "bg-pill text-pill-fg")}
          >
            {a.label}
          </button>
        ))}
      </div>
    </Modal>
  );
}
