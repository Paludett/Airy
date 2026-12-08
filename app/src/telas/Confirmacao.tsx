import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Plano } from "../bindings/Plano";
import type { Resumo } from "../bindings/Resumo";
import { useT } from "../i18n";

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
}  ) {
  const { t } = useT();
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
        <button onClick={onVoltar}>{t("conf.voltar")}</button>
        <h2>{t("conf.resumo")}</h2>
        <p>
          {t("conf.recuperado", { mb: mb(resumo.recuperado) })}
        </p>
        {resumo.aviso && <p role="alert">{t("conf.avisoFeita", { aviso: resumo.aviso })}</p>}
        <ul>
          {resumo.itens.map((r) => (
            <li key={r.id}>
              {r.ok ? "✔" : "✖"} {r.nome} — {r.ok
                ? r.admin
                  ? `${t("conf.admin")}${r.recuperado ? ` (${mb(r.recuperado)})` : ""}`
                  : `${mb(r.recuperado)} (${r.destino === "Lixeira" ? t("conf.lixeira") : t("conf.excluidoDeVez")})`
                : r.erro}
            </li>
          ))}
        </ul>
      </div>
    );
  }

  return (
    <div>
      <button onClick={onVoltar}>{t("conf.voltar")}</button>
      <h2>{t("conf.confirmar")}</h2>
      {erro && <p role="alert">{t("app.erro", { e: erro })}</p>}
      {!plano && !erro && <p>{t("conf.calculando")}</p>}
      {plano && (
        <>
          <p>
            {t("conf.nadaApagado", { mb: mb(plano.total) })}
          </p>
          {plano.itens.map((i) => (
            <section key={i.id} style={{ marginBottom: 16 }}>
              <h3>
                {i.nome}
                {i.tamanho != null && ` (${mb(i.tamanho)})`}
              </h3>
              {i.so_comando ? (
                <>
                  <p>{t("conf.soComando")}</p>
                  <pre>{i.comandos.join("\n")}</pre>
                </>
              ) : (
                <>
                  {i.admin ? (
                    <>
                      <p>
                        <strong>{t("conf.precisaAdmin")}</strong>
                        {t("conf.precisaAdminTxt")}
                      </p>
                      <pre>{i.comandos.join("\n")}</pre>
                    </>
                  ) : (
                    <p>
                      {t("conf.destino")}{" "}
                      {i.destino === "Lixeira" ? (
                        t("conf.lixeira")
                      ) : (
                        <strong style={{ color: "#cf222e" }}>{t("conf.definitiva")}</strong>
                      )}
                    </p>
                  )}
                  <ul>
                    {i.caminhos.map((c) => (
                      <li key={c}>
                        {i.so_conteudo ? t("conf.conteudoDe") : ""}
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
              <input type="checkbox" checked={marcouDef} onChange={(e) => setMarcouDef(e.target.checked)} /> {t("conf.entendo", { n: defs.length })}
            </label>
          )}
          {rodando && <button onClick={() => invoke("cancelar_limpeza")}>{t("app.cancelar")}</button>}{" "}
          <button onClick={executar} disabled={rodando || executaveis === 0}>
            {rodando ? t("conf.executando") : t("conf.executar")}
          </button>
        </>
      )}
    </div>
  );
}
