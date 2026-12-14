import { useId, type InputHTMLAttributes, type SelectHTMLAttributes } from "react";
import { ChevronDown, Search } from "lucide-react";

export function Campo({ rotulo, ajuda, erro, ...input }: InputHTMLAttributes<HTMLInputElement> & { rotulo: string; ajuda?: string; erro?: string }) {
  const id = useId();
  const nota = ajuda || erro ? `${id}-nota` : undefined;
  return (
    <div className="ui-campo">
      <label htmlFor={id}>{rotulo}</label>
      <input id={id} className="ui-input" aria-invalid={!!erro} aria-describedby={nota} {...input} />
      {erro ? <small id={nota} className="ui-erro" role="alert">{erro}</small> : ajuda ? <small id={nota}>{ajuda}</small> : null}
    </div>
  );
}

export function Busca({ className, ...input }: Omit<InputHTMLAttributes<HTMLInputElement>, "type">) {
  return (
    <span className={`ui-busca ${className ?? ""}`}>
      <Search size={16} aria-hidden="true" />
      <input type="search" {...input} />
    </span>
  );
}

export function Seletor({ className, ...select }: SelectHTMLAttributes<HTMLSelectElement>) {
  return (
    <span className="ui-seletor-caixa">
      <select className={`ui-seletor ${className ?? ""}`} {...select} />
      <ChevronDown size={14} aria-hidden="true" />
    </span>
  );
}
