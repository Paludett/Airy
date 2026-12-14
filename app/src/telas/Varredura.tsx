import { useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import { Check, Loader2 } from "lucide-react";
import Resultados from "./Resultados";
import Computador from "../hero/Computador";
import type { Evento } from "../bindings/Evento";
import type { Item } from "../bindings/Item";
import type { Opcoes } from "../bindings/Opcoes";
import { Banner } from "../ui/Banner";
import { Botao } from "../ui/Botao";
import { Numero } from "../ui/Numero";
import { Passos } from "../ui/Passos";
import { Switch } from "../ui/Switch";
import { useT } from "../i18n";
import { formatarTamanho } from "../formato";
import "./varredura.css";

type Etapa = { nome: string; itens: number | null };

export default function Varredura({ ativa }: { ativa: boolean }) {
  const { t } = useT();
  const [itens, setItens] = useState<Item[]>([]);
  const [etapas, setEtapas] = useState<Etapa[]>([]);
  const [erro, setErro] = useState<string | null>(null);
  const [carregando, setCarregando] = useState(false);
  const [fim, setFim] = useState(false);
  const [projetos, setProjetos] = useState(true);
  const [saindo, setSaindo] = useState(false); // clicou em Varrer: computador se desfaz
  const [desfeito, setDesfeito] = useState(false); // já se desfez; não volta até reabrir o app

  async function varrer() {
    setSaindo(true); // a varredura começa já; o computador se desfaz em paralelo
    setCarregando(true);
    setFim(false);
    setErro(null);
    setItens([]);
    setEtapas([]);
    const canal = new Channel<Evento>();
    canal.onmessage = (e) => {
      if (e.tipo === "item_encontrado") {
        setItens((v) => [...v, e]);
      } else if (e.tipo === "progresso") {
        setEtapas((v) =>
          v.some((x) => x.nome === e.etapa)
            ? v.map((x) => (x.nome === e.etapa ? { ...x, itens: e.itens } : x))
            : [...v, { nome: e.etapa, itens: e.itens }],
        );
      } else {
        setFim(true);
      }
    };
    try {
      const opcoes = await invoke<Opcoes>("opcoes_atuais");
      // vale só para esta varredura: a config salva não muda
      await invoke("escanear", { opcoes: { ...opcoes, sem_projetos: !projetos }, canal });
    } catch (e) {
      setErro(String(e));
    } finally {
      setCarregando(false);
    }
  }

  const total = itens.reduce((s, i) => s + (i.tamanho ?? 0), 0);

  const opcaoProjetos = (
    <label className="varr-opcao">
      <Switch marcado={projetos} onChange={setProjetos} disabled={carregando} aria-label={t("varr.projetos")} />
      {t("varr.projetos")}
    </label>
  );

  return (
    <div className="varr">
      {!desfeito && (
        <div className="varr-inicio">
          <Computador desfazer={saindo} onDesmontado={() => setDesfeito(true)} />
          {!saindo && (
            <>
              <p className="varr-texto">{t("varr.texto")}</p>
              <Botao variante="primario" tamanho="grande" onClick={varrer}>{t("app.varrer")}</Botao>
              {opcaoProjetos}
            </>
          )}
        </div>
      )}
      {erro && <Banner tipo="perigo">{t("app.erro", { e: erro })}</Banner>}
      {desfeito && (
        <div className="varr varr-fade">
          {!fim && <Passos atual={1} nomes={[t("varr.passo1"), t("varr.passo2"), t("varr.passo3"), t("varr.passo4")]} />}
          <Numero valor={formatarTamanho(total)} rolar rotulo={t("varr.encontrado")} />
          <ul className="varr-etapas">
            {etapas.map((x) => (
              <li key={x.nome}>
                {x.itens === null ? <Loader2 size={16} className="varr-gira" aria-hidden="true" /> : <Check size={16} aria-hidden="true" />}
                {x.nome}
                {x.itens !== null && t("app.etapaItens", { n: x.itens })}
              </li>
            ))}
          </ul>
          <div className="varr-acoes">
            {carregando ? (
              <Botao onClick={() => invoke("cancelar_varredura")}>{t("app.cancelar")}</Botao>
            ) : (
              <Botao variante="primario" onClick={varrer}>{t("app.varrer")}</Botao>
            )}
            {opcaoProjetos}
          </div>
          {(carregando || fim) && (
            <Resultados
              itens={itens}
              onRemovidos={(ok) => setItens((v) => v.filter((i) => !ok.includes(`${i.secao}|${i.nome}|${i.detalhe}`)))}
              ativa={ativa}
              semPassos={!fim}
            />
          )}
        </div>
      )}
    </div>
  );
}
