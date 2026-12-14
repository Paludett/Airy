import { useEffect, useId, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Config } from "../bindings/Config";
import { useT } from "../i18n";
import { Botao } from "../ui/Botao";
import { Campo, Seletor } from "../ui/Campos";
import { Painel } from "../ui/Painel";
import { Switch } from "../ui/Switch";
import "./configuracoes.css";

const MB = 1024 * 1024;
const linhas = (t: string) => t.split("\n").map((s) => s.trim()).filter(Boolean);
const paraBytes = (mb: string) => (mb.trim() === "" ? null : Math.round(Number(mb) * MB));
const paraMb = (b: number | null) => (b === null ? "" : String(b / MB));

export function aplicarTema(tema: string) {
  document.documentElement.dataset.tema = tema;
}

export default function Configuracoes({ onIdioma }: { onIdioma: (i: string) => void }) {
  const { t } = useT();
  const id = useId();
  const [cfg, setCfg] = useState<Config | null>(null);
  const [ignoradas, setIgnoradas] = useState("");
  const [protegidos, setProtegidos] = useState("");
  const [prog, setProg] = useState("");
  const [gig, setGig] = useState("");
  const [meses, setMeses] = useState("");
  const [msg, setMsg] = useState<string | null>(null);
  const [erroLim, setErroLim] = useState<string | undefined>();
  const [erroMeses, setErroMeses] = useState<string | undefined>();

  useEffect(() => {
    invoke<Config>("ler_config").then((c) => {
      setCfg(c);
      setIgnoradas(c.pastas_ignoradas.join("\n"));
      setProtegidos(c.protegidos.join("\n"));
      setProg(paraMb(c.min_programa));
      setGig(paraMb(c.min_gigante));
      setMeses(String(c.meses_projeto_parado));
    });
  }, []);

  if (!cfg) return <p>{t("cfg.carregando")}</p>;

  async function salvar() {
    if (!cfg) return;
    setMsg(null);
    setErroLim(undefined);
    setErroMeses(undefined);
    const n = [prog, gig].map((v) => (v.trim() === "" ? 0 : Number(v)));
    if (n.some((v) => !Number.isFinite(v) || v < 0)) {
      setErroLim(t("cfg.limiares"));
      return;
    }
    const mesesParado = Number(meses);
    if (!meses.trim() || !Number.isInteger(mesesParado) || mesesParado < 0 || mesesParado > 0xffffffff) {
      setErroMeses(t("cfg.mesesInvalido"));
      return;
    }
    const novo: Config = {
      ...cfg,
      pastas_ignoradas: linhas(ignoradas),
      protegidos: linhas(protegidos).map((s) => s.toLowerCase()),
      min_programa: paraBytes(prog),
      min_gigante: paraBytes(gig),
      meses_projeto_parado: mesesParado,
    };
    try {
      await invoke("salvar_config", { config: novo });
      setCfg(novo);
      setMsg(t("cfg.salvo"));
    } catch (e) {
      setMsg(t("app.erro", { e: String(e) }));
    }
  }

  function tema(v: string) {
    // Tema vale na hora e persiste junto com o resto ao salvar.
    setCfg({ ...cfg!, tema: v });
    aplicarTema(v);
  }

  return (
    <section className="cfg">
      <h2>{t("cfg.titulo")}</h2>
      <Painel>
        <Painel.Titulo>{t("cfg.grpAparencia")}</Painel.Titulo>
        <div className="cfg-grupo">
          <div className="ui-campo">
            <label htmlFor={`${id}-tema`}>{t("cfg.tema")}</label>
            <Seletor id={`${id}-tema`} value={cfg.tema} onChange={(e) => tema(e.target.value)}>
              <option value="auto">{t("cfg.tema.auto")}</option>
              <option value="claro">{t("cfg.tema.claro")}</option>
              <option value="escuro">{t("cfg.tema.escuro")}</option>
            </Seletor>
          </div>
          <div className="ui-campo">
            <label htmlFor={`${id}-idioma`}>{t("cfg.idioma")}</label>
            <Seletor
              id={`${id}-idioma`}
              value={cfg.idioma}
              onChange={(e) => {
                // Vale na hora e persiste ao salvar, como o tema.
                setCfg({ ...cfg, idioma: e.target.value });
                onIdioma(e.target.value);
              }}
            >
              <option value="auto">{t("cfg.idioma.auto")}</option>
              <option value="pt-BR">Português (Brasil)</option>
              <option value="en">English</option>
            </Seletor>
          </div>
        </div>
      </Painel>

      <Painel>
        <Painel.Titulo>{t("cfg.grpVarredura")}</Painel.Titulo>
        <div className="cfg-grupo">
          <Campo rotulo={t("cfg.programa")} value={prog} onChange={(e) => setProg(e.target.value)} inputMode="decimal" ajuda={t("cfg.limiaresAjuda")} erro={erroLim} />
          <Campo rotulo={t("cfg.gigante")} value={gig} onChange={(e) => setGig(e.target.value)} inputMode="decimal" ajuda={t("cfg.limiaresAjuda")} erro={erroLim} />
          <Campo rotulo={t("cfg.mesesProjeto")} type="number" min={0} step={1} value={meses} onChange={(e) => setMeses(e.target.value)} ajuda={t("cfg.mesesAjuda")} erro={erroMeses} />
          <div className="ui-campo">
            <label htmlFor={`${id}-ign`}>{t("cfg.ignoradas")}</label>
            <textarea id={`${id}-ign`} className="ui-input cfg-area" rows={4} placeholder={t("cfg.ignoradasEx")} value={ignoradas} onChange={(e) => setIgnoradas(e.target.value)} aria-describedby={`${id}-ign-a`} />
            <small id={`${id}-ign-a`}>{t("cfg.ignoradasAjuda")}</small>
          </div>
        </div>
      </Painel>

      <Painel>
        <Painel.Titulo>{t("cfg.grpProtecao")}</Painel.Titulo>
        <div className="ui-campo">
          <label htmlFor={`${id}-prot`}>{t("cfg.protegidos")}</label>
          <textarea id={`${id}-prot`} className="ui-input cfg-area" rows={4} placeholder={t("cfg.protegidosEx")} value={protegidos} onChange={(e) => setProtegidos(e.target.value)} aria-describedby={`${id}-prot-a`} />
          <small id={`${id}-prot-a`}>{t("cfg.protegidosAjuda")}</small>
        </div>
      </Painel>

      <Painel>
        <Painel.Titulo>{t("cfg.grpSeguranca")}</Painel.Titulo>
        <div className="cfg-seguro">
          <Switch marcado={cfg.modo_seguro} onChange={(v) => setCfg({ ...cfg, modo_seguro: v })} aria-labelledby={`${id}-seg`} aria-describedby={`${id}-seg-a`} />
          <div>
            <div id={`${id}-seg`}>{t("cfg.modoSeguro")}</div>
            <small id={`${id}-seg-a`}>{t("cfg.modoSeguroAjuda")}</small>
          </div>
        </div>
      </Painel>

      <div className="vidro cfg-rodape">
        <span role="status">{msg}</span>
        <Botao variante="primario" onClick={salvar}>{t("cfg.salvar")}</Botao>
      </div>
    </section>
  );
}
