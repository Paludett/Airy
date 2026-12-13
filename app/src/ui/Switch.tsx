import type { ButtonHTMLAttributes } from "react";

export function Switch({ marcado, onChange, className, ...rest }: Omit<ButtonHTMLAttributes<HTMLButtonElement>, "onChange"> & { marcado: boolean; onChange: (v: boolean) => void }) {
  return (
    <button type="button" role="switch" aria-checked={marcado} className={`ui-switch ${className ?? ""}`} onClick={() => onChange(!marcado)} {...rest}>
      <span className="ui-switch-bola" />
    </button>
  );
}
