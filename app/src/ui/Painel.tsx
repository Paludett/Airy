import type { HTMLAttributes } from "react";

function PainelBase({ regua, className, ...rest }: HTMLAttributes<HTMLElement> & { regua?: boolean }) {
  return <section className={`vidro ui-painel ${className ?? ""}`} {...rest}>{regua && <div className="ui-regua" aria-hidden="true" />}{rest.children}</section>;
}
function Titulo(props: HTMLAttributes<HTMLHeadingElement>) {
  return <h2 className="ui-painel-titulo" {...props} />;
}
export const Painel = Object.assign(PainelBase, { Titulo });
