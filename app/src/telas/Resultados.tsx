import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Confirmacao from "./Confirmacao";
import type { Config } from "../bindings/Config";
import type { Item } from "../bindings/Item";
import { ChevronDown, ChevronRight, Lock } from "lucide-react";
import { Banner } from "../ui/Banner";
import { Botao } from "../ui/Botao";
import { Busca, Seletor } from "../ui/Campos";
import { Checkbox } from "../ui/Checkbox";
import { Chip } from "../ui/Chip";
import { Numero } from "../ui/Numero";
import { Painel } from "../ui/Painel";
import { Passos } from "../ui/Passos";
import { TagRisco } from "../ui/Tags";
import "./resultados.css";
import type { Risco } from "../bindings/Risco";
import type { Secao } from "../bindings/Secao";
import { useT } from "../i18n";
import { formatarTamanho } from "../formato";

const COR: Record<Risco, string> = { Seguro: "var(--seguro)", Revisar: "var(--revisar)", Cuidado: "var(--cuidado)", Info: "var(--info)" };

// Chave estável do item (não há id): reaproveitável por dry-run/limpeza.
const ehPrograma = (i: Item) => i.secao === "ProgramasGrandes" || i.secao === "Bloatware";
export const chaveItem = (i: Item) => `${i.secao}|${i.nome}|${i.detalhe}`;

const RISCOS: Risco[] = ["Seguro", "Revisar", "Cuidado", "Info"];

export default function Resultados({
  itens,
  onRemovidos,
  ativa,
  semPassos,
}: {
  itens: Item[];
  onRemovidos: (ids: string[]) => void;
  ativa: boolean;
  semPassos?: boolean;
}) {
  const { t } = useT();
  const [secoes, setSecoes] = useState<[Secao, string][]>([]);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [risco, setRisco] = useState<Risco | "">("");
  const [busca, setBusca] = useState("");
  const [semUso, setSemUso] = useState(0); // 0 = sem filtro; N = só programas sem uso há N+ meses
  const [revisando, setRevisando] = useState(false);
  const [modoSeguro, setModoSeguro] = useState(false);
  const [fechadas, setFechadas] = useState<Set<Secao>>(new Set());
  const [abertos, setAbertos] = useState<Set<string>>(new Set());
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
  const virar = <K,>(set: Set<K>, k: K) => {
    const n = new Set(set);
    if (!n.delete(k)) n.add(k);
    return n;
  };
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
    <div className="res">
      {!semPassos && <Passos atual={2} />}
      <div className="res-filtros">
        <Busca placeholder={t("res.buscar")} aria-label={t("res.buscar")} value={busca} onChange={(e) => setBusca(e.target.value)} />
        <div className="ui-linha">
          {RISCOS.map((r) => (
            <Chip key={r} ativo={risco === r} onClick={() => setRisco(risco === r ? "" : r)}>
              {t(`res.${r.toLowerCase()}` as "res.seguro")}
            </Chip>
          ))}
          {itens.some(ehPrograma) && (
            <Seletor aria-label={t("res.semUso")} value={semUso} onChange={(e) => setSemUso(Number(e.target.value))}>
              <option value={0}>{t("res.semUso")}</option>
              {[3, 6, 12].map((n) => (
                <option key={n} value={n}>
                  {t("res.semUsoMais", { n })}
                </option>
              ))}
            </Seletor>
          )}
        </div>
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
        const nSel = selecionaveis.filter((i) => sel.has(chaveItem(i))).length;
        const total = lista.reduce((t, i) => t + (i.tamanho ?? 0), 0);
        const aberta = !fechadas.has(secao);
        return (
          <Painel key={secao} className="res-secao">
            <div className="res-cab">
              <Checkbox
                aria-label={t("res.selSecao", { t: titulo })}
                disabled={!selecionaveis.length}
                indeterminado={nSel > 0 && nSel < selecionaveis.length}
                checked={selecionaveis.length > 0 && nSel === selecionaveis.length}
                onChange={() => alternar(selecionaveis, nSel < selecionaveis.length)}
              />
              <button className="res-toggle" aria-expanded={aberta} onClick={() => setFechadas(virar(fechadas, secao))}>
                {aberta ? <ChevronDown size={16} aria-hidden="true" /> : <ChevronRight size={16} aria-hidden="true" />}
                <Painel.Titulo>{titulo}</Painel.Titulo>
                <span className="res-sub num">
                  {lista.length} {lista.length === 1 ? t("res.item") : t("res.itens")} · {formatarTamanho(total)}
                </span>
              </button>
            </div>
            {aberta &&
              lista.map((i) => {
                const k = chaveItem(i);
                const aberto = abertos.has(k);
                const uso = ehPrograma(i)
                  ? i.uso_meses == null
                    ? t("res.usoNenhum")
                    : i.uso_meses === 0
                      ? t("res.usoRecente")
                      : t(i.uso_meses === 1 ? "res.usoMes" : "res.usoMeses", { n: i.uso_meses })
                  : "";
                const temAv = av && secao === "Autoinicio" && i.risco === "Revisar";
                const temDetalhe = !!(i.detalhe || (secao === "Projetos" && i.nota) || temAv);
                return (
                  <div key={k}>
                    <div
                      className={`res-linha${i.bloqueado ? " res-bloq" : ""}`}
                      style={{ ["--cor" as string]: COR[i.risco], ["--p" as string]: `${((i.tamanho ?? 0) / maior) * 100}%` }}
                    >
                      <Checkbox
                        aria-label={i.nome}
                        disabled={!!i.bloqueado}
                        checked={!i.bloqueado && sel.has(k)}
                        onChange={(e) => alternar([i], e.target.checked)}
                      />
                      <TagRisco risco={i.risco} />
                      <span className="res-nome">
                        <span className="res-n">{i.nome}</span>
                        {i.bloqueado && (
                          <span className="res-motivo">
                            <Lock size={12} aria-hidden="true" /> {i.bloqueado}
                          </span>
                        )}
                      </span>
                      <span className="res-uso">{uso}</span>
                      <span className="res-tam num">{i.tamanho != null && formatarTamanho(i.tamanho)}</span>
                      {temDetalhe ? (
                        <button className="res-seta" aria-expanded={aberto} aria-label={`${t("res.detalhes")}: ${i.nome}`} onClick={() => setAbertos(virar(abertos, k))}>
                          {aberto ? <ChevronDown size={16} aria-hidden="true" /> : <ChevronRight size={16} aria-hidden="true" />}
                        </button>
                      ) : (
                        <span />
                      )}
                    </div>
                    {aberto && (
                      <div className="res-detalhe">
                        {i.detalhe && <div>{i.detalhe}</div>}
                        {secao === "Projetos" && i.nota && <div>{i.nota}</div>}
                        {temAv && (
                          <div className="ui-linha">
                            <Botao variante="fantasma" disabled={!!avAtual} onClick={() => verificar(k)}>
                              {avAtual === k ? t("res.avVerificando") : t("res.av")}
                            </Botao>
                            {avAtual === k && <Botao variante="fantasma" onClick={() => invoke("cancelar_antivirus")}>{t("res.avCancelar")}</Botao>}
                            {avRes[k] && <div role="status">{avRes[k]}</div>}
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                );
              })}
          </Painel>
        );
      })}
      <footer className="vidro res-rodape">
        <Numero
          valor={formatarTamanho(totalSel)}
          rotulo={`${marcados.length} ${marcados.length === 1 ? t("res.selecionado") : t("res.selecionados")}`}
        />
        {modoSeguro && <Banner tipo="info">{t("res.seguroMsg")}</Banner>}
        {aviso && <span role="status">{aviso}</span>}
        <div className="ui-linha">
          <Botao onClick={exportar}>{t("res.exportar")}</Botao>
          {!modoSeguro && (
            <Botao variante="primario" disabled={!marcados.length} onClick={() => setRevisando(true)}>
              {t("res.revisar.btn")}
            </Botao>
          )}
        </div>
      </footer>
    </div>
  );
}
