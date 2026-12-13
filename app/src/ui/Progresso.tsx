/** Sem `valor` (0–100) = indeterminado. */
export function Progresso({ valor, rotulo }: { valor?: number; rotulo?: string }) {
  const indeterminado = valor === undefined;
  return (
    <div
      className={`ui-progresso${indeterminado ? " ui-progresso--indet" : ""}`}
      role="progressbar"
      aria-label={rotulo}
      aria-busy={indeterminado || undefined}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={indeterminado ? undefined : Math.round(valor)}
    >
      <span style={indeterminado ? undefined : { width: `${Math.min(100, Math.max(0, valor))}%` }} />
    </div>
  );
}
