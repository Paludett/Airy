const NOMES = ["Varredura", "Resultados", "Confirmação", "Limpeza"];

/** `nomes` permite traduzir; precisa ter 4 itens. */
export function Passos({ atual, nomes = NOMES }: { atual: 1 | 2 | 3 | 4; nomes?: string[] }) {
  return (
    <nav className="ui-passos" aria-label={`${atual} / 4`}>
      <span className="ui-passos-rotulo num">[ {atual} / 4 ]</span>
      <ol>
        {nomes.map((n, i) => (
          <li key={n} aria-current={i + 1 === atual ? "step" : undefined}>{n}</li>
        ))}
      </ol>
    </nav>
  );
}
