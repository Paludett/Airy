import type { ButtonHTMLAttributes } from "react";

export function Chip({ ativo, className, ...rest }: ButtonHTMLAttributes<HTMLButtonElement> & { ativo?: boolean }) {
  return <button type="button" aria-pressed={!!ativo} className={`ui-chip ${className ?? ""}`} {...rest} />;
}
