import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Plano } from "../bindings/Plano";
import type { Resumo } from "../bindings/Resumo";

const mb = (b: number) =>
  b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${(b / 1048576).toFixed(0)} MB`;

// Tela de confirmação (dry-run) + execução (#32) + resumo. O backend revalida tudo.
export default function Confirmacao({
  ids,
  onVoltar,
  onExecutado,
}: {
  ids: string[];
  onVoltar: () => void;
  /** Ids que saíram do disco com sucesso: a lista e a seleção devem esquecê-los. */
  onExecutado: (ok: string[]) => void;
}) {
  const [plano, setPlano] = useState<Plano | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [resumo, setResumo] = useState<Resumo | null>(null);
  const [rodando, setRodando] = useState(false);
  const [marcouDef, setMarcouDef] = useState(false);
  useEffect(() => {
    invoke<Plano>("planejar_limpeza", { ids }).then(setPlano, (e) => setErro(String(e)));
  }, [ids]);

  const defs = plano?.itens.filter((i) => !i.so_comando && !i.admin && i.destino === "Definitivo") ?? [];
  const executaveis = plano?.itens.filter((i) => !i.so_comando).length ?? 0;

  async function executar() {
    setRodando(true);
    setErro(null);
    try {
      const r = await invoke<Resumo>("executar_limpeza", { ids, confirmouDefinitivo: marcouDef });
      setResumo(r);
      onExecutado(r.itens.filter((i) => i.ok).map((i) => i.id));
    } catch (e) {
      setErro(String(e));
    } finally {
      setRodando(false);
    }
  }

  if (resumo) {
    return (
      <div>
        <button onClick={onVoltar}>← Voltar à seleção</button>
        <h2>Resumo da limpeza</h2>
        <p>
          Espaço retirado do lugar de origem: <strong>{mb(resumo.recuperado)}</strong>. O que foi para a Lixeira
          só libera espaço no disco quando você esvaziá-la.
        </p>
        {resumo.aviso && <p role="alert">⚠ {resumo.aviso} A limpeza foi feita normalmente.</p>}
        <ul>
          {resumo.itens.map((r) => (
            <li key={r.id}>
              {r.ok ? "✔" : "✖"} {r.nome} — {r.ok
                ? r.admin
                  ? `executado como administrador${r.recuperado ? ` (${mb(r.recuperado)})` : ""}`
                  : `${mb(r.recuperado)} (${r.destino === "Lixeira" ? "Lixeira" : "excluído de vez"})`
                : r.erro}
            </li>
          ))}
        </ul>
      </div>
    );
  }

  return (
    <div>
      <button onClick={onVoltar}>← Voltar à seleção</button>
      <h2>Confirmar limpeza</h2>
      {erro && <p role="alert">Erro: {erro}</p>}
      {!plano && !erro && <p>Calculando…</p>}
      {plano && (
        <>
          <p>
            Nada foi apagado ainda. Espaço total a liberar: <strong>{mb(plano.total)}</strong>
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
                  {i.admin ? (
                    <>
                      <p>
                        <strong>🔒 Precisa de administrador:</strong> o sistema vai pedir senha/UAC só para esta ação
                        (o app continua sem admin). Se você recusar, só este item falha.
                      </p>
                      <pre>{i.comandos.join("\n")}</pre>
                    </>
                  ) : (
                    <p>
                      Destino:{" "}
                      {i.destino === "Lixeira" ? (
                        "Lixeira"
                      ) : (
                        <strong style={{ color: "#cf222e" }}>Exclusão definitiva (item regenerável)</strong>
                      )}
                    </p>
                  )}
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
          {defs.length > 0 && (
            <label style={{ display: "block", margin: "12px 0", color: "#cf222e" }}>
              <input type="checkbox" checked={marcouDef} onChange={(e) => setMarcouDef(e.target.checked)} /> Entendo que{" "}
              {defs.length} item(ns) de exclusão definitiva não vão para a Lixeira e não têm volta. Sem marcar, eles
              vão para a Lixeira.
            </label>
          )}
          {rodando && <button onClick={() => invoke("cancelar_limpeza")}>Cancelar</button>}{" "}
          <button onClick={executar} disabled={rodando || executaveis === 0}>
            {rodando ? "Executando…" : "Executar limpeza"}
          </button>
        </>
      )}
    </div>
  );
}
