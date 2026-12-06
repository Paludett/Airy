import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Plano } from "../bindings/Plano";

const mb = (b: number) =>
  b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${(b / 1048576).toFixed(0)} MB`;

// Tela de confirmação (dry-run): só mostra o que seria feito. Não executa nada (#32).
export default function Confirmacao({ ids, onVoltar }: { ids: string[]; onVoltar: () => void }) {
  const [plano, setPlano] = useState<Plano | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  useEffect(() => {
    invoke<Plano>("planejar_limpeza", { ids }).then(setPlano, (e) => setErro(String(e)));
  }, [ids]);

  return (
    <div>
      <button onClick={onVoltar}>← Voltar à seleção</button>
      <h2>Confirmar limpeza (simulação)</h2>
      {erro && <p role="alert">Erro: {erro}</p>}
      {!plano && !erro && <p>Calculando…</p>}
      {plano && (
        <>
          <p>
            Nada foi apagado. Espaço total a liberar: <strong>{mb(plano.total)}</strong>
          </p>
          {plano.itens.map((i) => (
            <section key={i.id} style={{ marginBottom: 16 }}>
              <h3>
                {i.nome}
                {i.tamanho != null && ` (${mb(i.tamanho)})`}
              </h3>
              {i.so_comando ? (
                <>
                  <p>Só comando — o app não executa isto:</p>
                  <pre>{i.comandos.join("\n")}</pre>
                </>
              ) : (
                <>
                  <p>
                    Destino:{" "}
                    {i.destino === "Lixeira" ? (
                      "Lixeira"
                    ) : (
                      <strong style={{ color: "#cf222e" }}>Exclusão definitiva (item regenerável)</strong>
                    )}
                  </p>
                  <ul>
                    {i.caminhos.map((c) => (
                      <li key={c}>
                        {i.so_conteudo ? "conteúdo de " : ""}
                        <code>{c}</code>
                      </li>
                    ))}
                  </ul>
                </>
              )}
            </section>
          ))}
        </>
      )}
    </div>
  );
}
