import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Check, TriangleAlert, X } from "lucide-react";
import type { Plano } from "../bindings/Plano";
import type { ItemPlano } from "../bindings/ItemPlano";
import type { Resumo } from "../bindings/Resumo";
import { useT } from "../i18n";
import { formatarTamanho } from "../formato";
import { Banner } from "../ui/Banner";
import { Botao } from "../ui/Botao";
import { Checkbox } from "../ui/Checkbox";
import { Numero } from "../ui/Numero";
import { Painel } from "../ui/Painel";
import { Passos } from "../ui/Passos";
import { Progresso } from "../ui/Progresso";
import { TagDestino } from "../ui/Tags";
import "./confirmacao.css";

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
  const { t } = useT();
  const [plano, setPlano] = useState<Plano | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [resumo, setResumo] = useState<Resumo | null>(null);
  const [rodando, setRodando] = useState(false);
  const [marcouDef, setMarcouDef] = useState(false);
  useEffect(() => {
    invoke<Plano>("planejar_limpeza", { ids }).then(setPlano, (e) => setErro(String(e)));
  }, [ids]);

  const itens = plano?.itens ?? [];
  const defs = itens.filter((i) => !i.so_comando && !i.admin && i.destino === "Definitivo");
  const lixo = itens.filter((i) => !i.so_comando && !i.admin && i.destino === "Lixeira");
  const admins = itens.filter((i) => !i.so_comando && i.admin);
  const comandos = itens.filter((i) => i.so_comando);
  const nDef = marcouDef ? defs.length : 0;
  const nLix = lixo.length + defs.length - nDef; // definitivos sem confirmação vão para a Lixeira
  const executaveis = lixo.length + defs.length + admins.length;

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

  const voltar = <Botao variante="fantasma" onClick={onVoltar} disabled={rodando}>{t("conf.voltar")}</Botao>;

  if (resumo) {
    const falhas = resumo.itens.filter((r) => !r.ok);
    const oks = resumo.itens.filter((r) => r.ok);
    return (
      <div className="conf">
        <Passos atual={4} />
        <Painel className="conf-resumo">
          <Numero valor={formatarTamanho(resumo.recuperado)} rotulo={t("conf.rotuloRecuperado")} />
          {oks.some((r) => r.destino === "Lixeira" && !r.admin) && <p className="conf-nota">{t("conf.notaLixeira")}</p>}
        </Painel>
        {falhas.length > 0 && (
          <Banner tipo="perigo">
            <strong>{t("conf.falhas", { n: falhas.length })}</strong>
            <ul>
              {falhas.map((r) => (
                <li key={r.id}>{r.nome} — {r.erro}</li>
              ))}
            </ul>
          </Banner>
        )}
        {resumo.aviso && <Banner tipo="aviso">{t("conf.avisoFeita", { aviso: resumo.aviso })}</Banner>}
        <Painel className="conf-grupo">
          {[...falhas, ...oks].map((r) => (
            <div key={r.id} className="conf-item">
              <div className="conf-nome">
                {r.ok ? <Check size={16} aria-hidden="true" /> : <X size={16} color="var(--perigo)" aria-hidden="true" />}
                <span>{r.nome}</span>
                {r.ok && (r.admin ? <span className="conf-nota">{t("conf.admin")}</span> : <TagDestino destino={r.destino} />)}
                {r.ok && r.recuperado > 0 && <span className="conf-tam">{formatarTamanho(r.recuperado)}</span>}
              </div>
            </div>
          ))}
        </Painel>
        <div className="conf-acoes">{voltar}</div>
      </div>
    );
  }

  const grupo = (titulo: string, lista: ItemPlano[], comComandos = false) =>
    lista.length > 0 && (
      <Painel className="conf-grupo">
        <Painel.Titulo>{titulo}</Painel.Titulo>
        {lista.map((i) => itemPlano(i, comComandos))}
      </Painel>
    );

  function itemPlano(i: ItemPlano, comComandos: boolean) {
    return (
      <div key={i.id} className="conf-item">
        <div className="conf-nome">
          <strong>{i.nome}</strong>
          {i.tamanho != null && <span className="conf-tam">{formatarTamanho(i.tamanho)}</span>}
        </div>
        {comComandos && <pre>{i.comandos.join("\n")}</pre>}
        {i.caminhos.length > 0 && (
          <details>
            <summary>{t("conf.caminhos", { n: i.caminhos.length })}</summary>
            <ul>
              {i.caminhos.map((c) => (
                <li key={c}>
                  {i.so_conteudo ? t("conf.conteudoDe") : ""}
                  <code>{c}</code>
                </li>
              ))}
            </ul>
          </details>
        )}
      </div>
    );
  }

  const base =
    nLix > 0 && nDef > 0
      ? t("conf.ctaLixeiraDef", { n: nLix, m: nDef })
      : nLix > 0
        ? t("conf.ctaLixeira", { n: nLix })
        : nDef > 0
          ? t("conf.ctaDef", { m: nDef })
          : "";
  const rotuloCta = !base
    ? t("conf.ctaAdmin", { n: admins.length })
    : admins.length > 0
      ? t("conf.eAdmin", { base, n: admins.length })
      : base;

  return (
    <div className="conf">
      <Passos atual={rodando ? 4 : 3} />
      <div className="ui-linha">{voltar}</div>
      {erro && <Banner tipo="perigo">{t("app.erro", { e: erro })}</Banner>}
      {!plano && !erro && <p>{t("conf.calculando")}</p>}
      {plano && (
        <>
          <Painel className="conf-resumo">
            <Numero valor={formatarTamanho(plano.total)} rotulo={t("conf.rotuloTotal")} />
            <div>
              <p className="conf-nota">{t("conf.nadaApagado", { mb: formatarTamanho(plano.total) })}</p>
              <div className="conf-cont">
                {lixo.length > 0 && <span>{t("conf.nLixeira", { n: lixo.length })}</span>}
                {defs.length > 0 && <span>{t("conf.nDef", { n: defs.length })}</span>}
                {admins.length > 0 && <span>{t("conf.nAdmin", { n: admins.length })}</span>}
                {comandos.length > 0 && <span>{t("conf.nComando", { n: comandos.length })}</span>}
              </div>
            </div>
          </Painel>
          {defs.length > 0 && (
            <Painel className="conf-grupo conf-perigo">
              <Painel.Titulo>
                <TriangleAlert size={20} aria-hidden="true" />
                {t("conf.grpDef")}
              </Painel.Titulo>
              <p className="conf-nota">{t("conf.perigoTitulo")}. {t("conf.semMarcar")}</p>
              {defs.map((i) => itemPlano(i, false))}
              <label className="conf-entendo">
                <Checkbox checked={marcouDef} disabled={rodando} onChange={(e) => setMarcouDef(e.target.checked)} />
                <span>{t("conf.entendo", { n: defs.length })}</span>
              </label>
            </Painel>
          )}
          {grupo(t("conf.grpLixeira"), lixo)}
          {grupo(t("conf.grpAdmin"), admins, true)}
          {admins.length > 0 && <p className="conf-nota">{t("conf.precisaAdminTxt").trim()}</p>}
          {grupo(t("conf.grpComando"), comandos, true)}
          {executaveis === 0 && <Banner tipo="info">{t("conf.nadaExecutavel")}</Banner>}
          {rodando && <Progresso rotulo={t("conf.executando")} />}
          <div className="conf-acoes">
            {rodando && <Botao onClick={() => invoke("cancelar_limpeza")}>{t("app.cancelar")}</Botao>}
            <Botao
              variante={nDef > 0 ? "perigo" : "primario"}
              tamanho="grande"
              onClick={executar}
              disabled={rodando || executaveis === 0}
            >
              {rodando ? t("conf.executando") : rotuloCta}
            </Botao>
          </div>
        </>
      )}
    </div>
  );
}
