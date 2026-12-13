import type { ButtonHTMLAttributes, ReactNode } from "react";

export type BotaoProps = ButtonHTMLAttributes<HTMLButtonElement> & {
  variante?: "primario" | "secundario" | "perigo" | "fantasma";
  tamanho?: "normal" | "grande";
  icone?: ReactNode;
};

export function Botao({ variante = "secundario", tamanho = "normal", icone, className, children, type = "button", ...rest }: BotaoProps) {
  return (
    <button type={type} className={`ui-botao ui-botao--${variante} ui-botao--${tamanho} ${className ?? ""}`} {...rest}>
      {icone}
      {children}
    </button>
  );
}
