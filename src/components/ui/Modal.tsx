import { useLayoutEffect, useRef, type MouseEvent, type ReactNode } from "react";
import { cx } from "./controls";

interface Props {
  label: string;
  onClose: () => void;
  className?: string;
  children: ReactNode;
}

const supportsClosedBy = "closedBy" in HTMLDialogElement.prototype;

/** Diálogo nativo: foco atrapado y Esc incluidos. Se cierra también al pulsar fuera. */
export function Modal({ label, onClose, className, children }: Props) {
  const ref = useRef<HTMLDialogElement>(null);
  const pressedOutside = useRef(false);

  useLayoutEffect(() => {
    const dialog = ref.current!;
    dialog.showModal();
    return () => dialog.close();
  }, []);

  // WebKit aún no admite `closedby`.
  const isOutside = (e: MouseEvent<HTMLDialogElement>) => {
    if (e.target !== e.currentTarget) return false;
    const r = e.currentTarget.getBoundingClientRect();
    return !(r.top <= e.clientY && e.clientY <= r.bottom && r.left <= e.clientX && e.clientX <= r.right);
  };
  // Pulsar y soltar deben ser fuera: arrastrar una selección hacia el fondo no cierra.
  const onPointerDown = (e: MouseEvent<HTMLDialogElement>) => void (pressedOutside.current = isOutside(e));
  const onClick = (e: MouseEvent<HTMLDialogElement>) => {
    if (!supportsClosedBy && pressedOutside.current && isOutside(e)) e.currentTarget.close();
  };

  return (
    <dialog
      ref={ref}
      {...{ closedby: "any" }}
      aria-label={label}
      onClose={onClose}
      onPointerDown={onPointerDown}
      onClick={onClick}
      className={cx("anim-pop max-w-[calc(100vw-32px)] rounded-2xl border border-line bg-card text-fg shadow-(--shadow-lg)", className)}
    >
      {children}
    </dialog>
  );
}
