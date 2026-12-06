import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Item } from "../bindings/Item";
import type { Risco } from "../bindings/Risco";
import type { Secao } from "../bindings/Secao";

const TAG: Record<Risco, { texto: string; cor: string }> = {
  Seguro: { texto: "seguro", cor: "#1a7f37" },
  Revisar: { texto: "atenção", cor: "#9a6700" },
  Cuidado: { texto: "cuidado", cor: "#cf222e" },
  Info: { texto: "info", cor: "#57606a" },
};

const mb = (b: number) =>
  b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${(b / 1048576).toFixed(0)} MB`;

export default function Resultados({ itens }: { itens: Item[] }) {
  const [secoes, setSecoes] = useState<[Secao, string][]>([]);
  useEffect(() => {
    invoke<[Secao, string][]>("secoes").then(setSecoes);
  }, []);
  const maior = Math.max(1, ...itens.map((i) => i.tamanho ?? 0));

  return (
    <div>
      {secoes.map(([secao, titulo]) => {
        const lista = itens
          .filter((i) => i.secao === secao)
          .sort((a, b) => (b.tamanho ?? -1) - (a.tamanho ?? -1));
        if (!lista.length) return null;
        const total = lista.reduce((t, i) => t + (i.tamanho ?? 0), 0);
        return (
          <section key={secao}>
            <h2>
              {titulo} — {lista.length} {lista.length === 1 ? "item" : "itens"}, {mb(total)}
            </h2>
            {lista.map((i, n) => {
              const tag = TAG[i.risco];
              return (
                <div key={n} style={{ marginBottom: 8 }}>
                  <span
                    style={{ background: tag.cor, color: "#fff", borderRadius: 4, padding: "0 6px", marginRight: 8, fontSize: 12 }}
                  >
                    {tag.texto}
                  </span>
                  {i.nome}
                  {i.tamanho != null && ` (${mb(i.tamanho)})`}
                  <div style={{ background: "#eee", height: 6, borderRadius: 3 }}>
                    <div
                      style={{ width: `${((i.tamanho ?? 0) / maior) * 100}%`, height: 6, borderRadius: 3, background: tag.cor }}
                    />
                  </div>
                </div>
              );
            })}
          </section>
        );
      })}
    </div>
  );
}
