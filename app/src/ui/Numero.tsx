/** Número grande (Sarabun 200). `rolar`: cada dígito rola até o valor (odômetro). */
export function Numero({ valor, rolar, rotulo }: { valor: string; rolar?: boolean; rotulo: string }) {
  return (
    <div className="ui-numero-bloco">
      <div className="ui-numero num" role="img" aria-label={`${rotulo}: ${valor}`}>
        {rolar
          ? [...valor].map((c, i) =>
              /\d/.test(c) ? (
                <span key={i} className="ui-dig" aria-hidden="true">
                  <span style={{ transform: `translateY(-${Number(c)}em)` }}>{"0123456789".replace(/(.)/g, "$1\n")}</span>
                </span>
              ) : (
                <span key={i} aria-hidden="true">{c === " " ? "\u00a0" : c}</span>
              ),
            )
          : <span aria-hidden="true">{valor}</span>}
      </div>
      <div className="ui-numero-rotulo">{rotulo}</div>
    </div>
  );
}
