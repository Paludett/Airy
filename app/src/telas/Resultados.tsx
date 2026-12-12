import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Confirmacao from "./Confirmacao";
import type { Config } from "../bindings/Config";
import type { Item } from "../bindings/Item";
import type { Risco } from "../bindings/Risco";
import type { Secao } from "../bindings/Secao";
import { useT, type Chave } from "../i18n";

const TAG: Record<Risco, { texto: Chave; cor: string }> = {
  Seguro: { texto: "res.seguro", cor: "#1a7f37" },
  Revisar: { texto: "res.revisar", cor: "#9a6700" },
  Cuidado: { texto: "res.cuidado", cor: "#cf222e" },
  Info: { texto: "res.info", cor: "#57606a" },
};

const mb = (b: number) =>
  b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${(b / 1048576).toFixed(0)} MB`;

// Chave estável do item (não há id): reaproveitável por dry-run/limpeza.
const ehPrograma = (i: Item) => i.secao === "ProgramasGrandes" || i.secao === "Bloatware";
export const chaveItem = (i: Item) => `${i.secao}|${i.nome}|${i.detalhe}`;

const RISCOS: Risco[] = ["Seguro", "Revisar", "Cuidado", "Info"];

export default function Resultados({
  itens,
  onRemovidos,
  ativa,
}: {
  itens: Item[];
  onRemovidos: (ids: string[]) => void;
  ativa: boolean;
}) {
  const { t } = useT();
  const [secoes, setSecoes] = useState<[Secao, string][]>([]);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [risco, setRisco] = useState<Risco | "">("");
  const [busca, setBusca] = useState("");
  const [semUso, setSemUso] = useState(0); // 0 = sem filtro; N = só programas sem uso há N+ meses
  const [revisando, setRevisando] = useState(false);
  const [modoSeguro, setModoSeguro] = useState(false);
  const [aviso, setAviso] = useState("");
  const [av, setAv] = useState<string | null>(null); // antivírus disponível (null = esconde o botão)
  const [avAtual, setAvAtual] = useState(""); // id em verificação (uma por vez)
  const [avRes, setAvRes] = useState<Record<string, string>>({});
  const verificar = async (id: string) => {
    setAvAtual(id);
    try {
      setAvRes((r) => ({ ...r, [id]: "" }));
      const txt = await invoke<string>("verificar_antivirus", { id });
      setAvRes((r) => ({ ...r, [id]: txt }));
    } catch (e) {
      setAvRes((r) => ({ ...r, [id]: String(e) }));
    } finally {
      setAvAtual("");
    }
  };
  const exportar = async () => {
    const pasta = await invoke<string | null>("escolher_pasta");
    if (!pasta) return;
    try {
      let r: string[];
      try {
        r = await invoke<string[]>("exportar_relatorio", { pasta, sobrescrever: false });
      } catch (e) {
        if (!String(e).startsWith("ja_existe")) throw e;
        if (!(await invoke<boolean>("confirmar_sobrescrever", { detalhe: String(e).slice(10) }))) {
          setAviso(t("res.cancelada"));
          return;
        }
        r = await invoke<string[]>("exportar_relatorio", { pasta, sobrescrever: true });
      }
      setAviso(t("res.exportado", { r: r.join(" / ") }));
    } catch (e) {
      setAviso(t("res.naoExportou", { e: String(e) }));
    }
  };
  const termo = busca.trim().toLowerCase();
  const visiveis = itens.filter(
    (i) => (!risco || i.risco === risco) && (!termo || i.nome.toLowerCase().includes(termo)) &&
      (!semUso || !ehPrograma(i) || (i.uso_meses != null && i.uso_meses >= semUso)),
  );
  const marcados = itens.filter((i) => !i.bloqueado && sel.has(chaveItem(i)));
  const totalSel = marcados.reduce((t, i) => t + (i.tamanho ?? 0), 0);
  const alternar = (lista: Item[], ligar: boolean) =>
    setSel((v) => {
      const n = new Set(v);
      lista.forEach((i) => (ligar ? n.add(chaveItem(i)) : n.delete(chaveItem(i))));
      return n;
    });
  useEffect(() => {
    invoke<[Secao, string][]>("secoes").then(setSecoes);
    invoke<string | null>("antivirus_disponivel").then(setAv).catch(() => setAv(null));
    invoke<Config>("ler_config").then((c) => setModoSeguro(c.modo_seguro));
  }, [ativa]); // recarrega ao voltar à aba (idioma/modo seguro podem ter mudado)
  const maior = Math.max(1, ...itens.map((i) => i.tamanho ?? 0));

  if (revisando && !modoSeguro)
    return (
      <Confirmacao
        ids={marcados.map(chaveItem)}
        onVoltar={() => setRevisando(false)}
        onExecutado={(ok) => {
          setSel((v) => new Set([...v].filter((k) => !ok.includes(k))));
          onRemovidos(ok);
        }}
      />
    );

  return (
    <div>
      <div style={{ margin: "12px 0" }}>
        <input
          type="search"
          placeholder={t("res.buscar")}
          value={busca}
          onChange={(e) => setBusca(e.target.value)}
        />{" "}
        <select value={risco} onChange={(e) => setRisco(e.target.value as Risco | "")}>
          <option value="">{t("res.todosRiscos")}</option>
          {RISCOS.map((r) => (
            <option key={r} value={r}>
              {t(TAG[r].texto)}
            </option>
          ))}
        </select>{" "}
        {itens.some(ehPrograma) && (
          <select value={semUso} onChange={(e) => setSemUso(Number(e.target.value))}>
            <option value={0}>{t("res.semUso")}</option>
            {[3, 6, 12].map((n) => (
              <option key={n} value={n}>
                {t("res.semUsoMais", { n })}
              </option>
            ))}
          </select>
        )}
      </div>
      {!visiveis.length && <p>{t("res.nenhum")}</p>}
      {secoes.map(([secao, titulo]) => {
        const lista = visiveis
          .filter((i) => i.secao === secao)
          .sort((a, b) => {
            if (secao === "Projetos" && (a.risco === "Seguro") !== (b.risco === "Seguro")) {
              return a.risco === "Seguro" ? -1 : 1;
            }
            return (b.tamanho ?? -1) - (a.tamanho ?? -1);
          });
        if (!lista.length) return null;
        const selecionaveis = lista.filter((i) => !i.bloqueado);
        const total = lista.reduce((t, i) => t + (i.tamanho ?? 0), 0);
        return (
          <section key={secao}>
            <h2>
              <input
                type="checkbox"
                aria-label={t("res.selSecao", { t: titulo })}
                disabled={!selecionaveis.length}
                checked={selecionaveis.length > 0 && selecionaveis.every((i) => sel.has(chaveItem(i)))}
                onChange={(e) => alternar(selecionaveis, e.target.checked)}
              />{" "}
              {titulo} — {lista.length} {lista.length === 1 ? t("res.item") : t("res.itens")}, {mb(total)}
            </h2>
            {lista.map((i) => {
              const tag = TAG[i.risco];
              return (
                <div key={chaveItem(i)} style={{ marginBottom: 8 }}>
                  <span
                    style={{ background: tag.cor, color: "#fff", borderRadius: 4, padding: "0 6px", marginRight: 8, fontSize: 12 }}
                  >
                    {t(tag.texto)}
                  </span>
                  <label>
                    <input
                      type="checkbox"
                      disabled={!!i.bloqueado}
                      checked={!i.bloqueado && sel.has(chaveItem(i))}
                      onChange={(e) => alternar([i], e.target.checked)}
                    />{" "}
                    {i.nome}
                  </label>
                  {i.tamanho != null && ` (${mb(i.tamanho)})`}
                  {i.bloqueado && <div>{i.bloqueado}</div>}
                  {ehPrograma(i) && (
                    <div>
                      {i.uso_meses == null
                        ? t("res.usoNenhum")
                        : i.uso_meses === 0
                          ? t("res.usoRecente")
                          : t(i.uso_meses === 1 ? "res.usoMes" : "res.usoMeses", { n: i.uso_meses })}
                    </div>
                  )}
                  {av && secao === "Autoinicio" && i.risco === "Revisar" && (
                    <div>
                      <button disabled={!!avAtual} onClick={() => verificar(chaveItem(i))}>
                        {avAtual === chaveItem(i) ? t("res.avVerificando") : t("res.av")}
                      </button>{" "}
                      {avAtual === chaveItem(i) && (
                        <button onClick={() => invoke("cancelar_antivirus")}>{t("res.avCancelar")}</button>
                      )}
                      {avRes[chaveItem(i)] && <div role="status">{avRes[chaveItem(i)]}</div>}
                    </div>
                  )}
                  {secao === "Projetos" && i.nota && <div>{i.nota}</div>}
                  <div style={{ background: "var(--trilho)", height: 6, borderRadius: 3 }}>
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
      <footer style={{ position: "sticky", bottom: 0, background: "var(--fundo)", borderTop: "1px solid var(--borda)", padding: 8 }}>
        {marcados.length} {marcados.length === 1 ? t("res.selecionado") : t("res.selecionados")} — {mb(totalSel)}{" "}
        <button onClick={exportar}>{t("res.exportar")}</button>{" "}
        {aviso && <span role="status">{aviso}</span>}{" "}
        {modoSeguro ? (
          <strong role="status">{t("res.seguroMsg")}</strong>
        ) : (
          <button disabled={!marcados.length} onClick={() => setRevisando(true)}>
            {t("res.revisar.btn")}
          </button>
        )}
      </footer>
    </div>
  );
}
