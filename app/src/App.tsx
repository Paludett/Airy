import { useEffect, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import Resultados from "./telas/Resultados";
import Historico from "./telas/Historico";
import Configuracoes, { aplicarTema } from "./telas/Configuracoes";
import type { Config } from "./bindings/Config";
import type { Evento } from "./bindings/Evento";
import type { Item } from "./bindings/Item";
import type { Opcoes } from "./bindings/Opcoes";
import { I18nProvider, resolver, useT } from "./i18n";

type Etapa = { nome: string; itens: number | null };

export default function App() {
  const [idioma, setIdioma] = useState("auto");
  useEffect(() => {
    invoke<Config>("ler_config").then((c) => setIdioma(c.idioma));
  }, []);
  return (
    <I18nProvider idioma={resolver(idioma)}>
      <Conteudo onIdioma={setIdioma} />
    </I18nProvider>
  );
}

function Conteudo({ onIdioma }: { onIdioma: (i: string) => void }) {
  const { t } = useT();
  const [itens, setItens] = useState<Item[]>([]);
  const [etapas, setEtapas] = useState<Etapa[]>([]);
  const [erro, setErro] = useState<string | null>(null);
  const [carregando, setCarregando] = useState(false);
  const [fim, setFim] = useState(false);
  const [tela, setTela] = useState<"varredura" | "historico" | "config">("varredura");

  const [aviso, setAviso] = useState<string | null>(null);

  useEffect(() => {
    invoke<string | null>("aviso_permissao").then(setAviso);
    invoke<Config>("ler_config").then((c) => aplicarTema(c.tema));
  }, []);

  async function varrer() {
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
      await invoke("escanear", { opcoes, canal });
    } catch (e) {
      setErro(String(e));
    } finally {
      setCarregando(false);
    }
  }

  return (
    <main style={{ fontFamily: "sans-serif", padding: 24 }}>
      <h1>limpa-pc</h1>
      {aviso && <p role="alert">⚠ {aviso}</p>}
      <nav>
        <button onClick={() => setTela("varredura")} disabled={tela === "varredura"}>
          {t("nav.varredura")}
        </button>{" "}
        <button onClick={() => setTela("historico")} disabled={tela === "historico"}>
          {t("nav.historico")}
        </button>{" "}
        <button onClick={() => setTela("config")} disabled={tela === "config"}>
          {t("nav.config")}
        </button>
      </nav>
      {tela === "config" && <Configuracoes onIdioma={onIdioma} />}
      {tela === "historico" && <Historico />}
      {/* sempre montado, só escondido: preserva seleção/filtros/revisão ao trocar de aba */}
      <div hidden={tela !== "varredura"}>
      <button onClick={varrer} disabled={carregando}>
        {carregando ? t("app.varrendo") : t("app.varrer")}
      </button>{" "}
      {carregando && <button onClick={() => invoke("cancelar_varredura")}>{t("app.cancelar")}</button>}
      {erro && <p role="alert">{t("app.erro", { e: erro })}</p>}
      <ul>
        {etapas.map((x) => (
          <li key={x.nome}>
            {x.itens === null ? "⏳" : "✔"} {x.nome}
            {x.itens !== null && t("app.etapaItens", { n: x.itens })}
          </li>
        ))}
      </ul>
      {(carregando || fim) && <p>{t("app.encontrados", { n: itens.length, fim: fim ? t("app.concluido") : "" })}</p>}
      {fim && <Resultados
          itens={itens}
          onRemovidos={(ok) => setItens((v) => v.filter((i) => !ok.includes(`${i.secao}|${i.nome}|${i.detalhe}`)))}
          ativa={tela === "varredura"}
        />}
      </div>
    </main>
  );
}
