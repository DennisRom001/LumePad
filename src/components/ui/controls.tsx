import type { LucideIcon } from "lucide-react";
import type { ButtonHTMLAttributes } from "react";

export const cx = (...parts: (string | false | null | undefined)[]) => parts.filter(Boolean).join(" ");

interface IconButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  icon: LucideIcon;
  label: string;
  active?: boolean;
}

export function IconButton({ icon: Icon, label, active, className, ...rest }: IconButtonProps) {
  return (
    <button
      type="button"
      title={label}
      aria-label={label}
      aria-pressed={active}
      className={cx(
        "grid size-8 shrink-0 place-items-center rounded-lg transition-colors hover:bg-current/10 disabled:pointer-events-none disabled:opacity-40",
        active && "bg-current/12",
        className,
      )}
      {...rest}
    >
      <Icon size={17} strokeWidth={1.8} aria-hidden />
    </button>
  );
}

/**
 * Pista de 44×24 con 2 px de relleno: quedan 40 px útiles y el círculo de 20 px
 * recorre exactamente 20 px, así que nunca sale del borde.
 */
export function Switch({ checked, onChange, label }: { checked: boolean; onChange: (v: boolean) => void; label: string }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      onClick={() => onChange(!checked)}
      className={cx(
        "box-border flex h-6 w-11 shrink-0 items-center overflow-hidden rounded-full p-0.5 transition-colors duration-200",
        checked ? "bg-accent" : "bg-(--switch-off)",
      )}
    >
      <span
        className={cx(
          "pointer-events-none block size-5 shrink-0 rounded-full bg-white shadow-sm transition-transform duration-200 ease-out",
          checked ? "translate-x-5" : "translate-x-0",
        )}
      />
    </button>
  );
}

export function Segmented<T extends string>({ value, options, onChange, label }: {
  value: T; options: { value: T; label: string }[]; onChange: (v: T) => void; label: string;
}) {
  return (
    <div role="group" aria-label={label} className="inline-flex rounded-xl bg-surface-2 p-1">
      {options.map((o) => (
        <button
          key={o.value}
          type="button"
          aria-pressed={o.value === value}
          onClick={() => onChange(o.value)}
          className={cx(
            "rounded-lg px-3 py-1.5 text-[13px] transition-colors",
            o.value === value ? "bg-surface font-medium text-fg shadow-(--shadow) dark:bg-line" : "text-muted hover:text-fg",
          )}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}
