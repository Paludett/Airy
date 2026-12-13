import { useEffect, useRef, type InputHTMLAttributes } from "react";

export function Checkbox({ indeterminado, className, ...rest }: Omit<InputHTMLAttributes<HTMLInputElement>, "type"> & { indeterminado?: boolean }) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = !!indeterminado;
  });
  return <input ref={ref} type="checkbox" className={`ui-checkbox ${className ?? ""}`} {...rest} />;
}
