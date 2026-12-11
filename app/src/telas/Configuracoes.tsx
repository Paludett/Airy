import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Config } from "../bindings/Config";
import { useT } from "../i18n";

const MB = 1024 * 1024;
const linhas = (t: string) => t.split("\n").map((s) => s.trim()).filter(Boolean);
const paraBytes = (mb: string) => (mb.trim() === "" ? null : Math.round(Number(mb) * MB));
const paraMb = (b: number | null) => (b === null ? "" : String(b / MB));

export function aplicarTema(tema: string) {
  document.documentElement.dataset.tema = tema;
}

export default function Configuracoes({ onIdioma }: { onIdioma: (i: string) => void }) {
  const { t } = useT();
  const [cfg, setCfg] = useState<Config | null>(null);
  const [ignoradas, setIgnoradas] = useState("");
  const [protegidos, setProtegidos] = useState("");
  const [prog, setProg] = useState("");
  const [gig, setGig] = useState("");
  const [meses, setMeses] = useState("");
  const [msg, setMsg] = useState<string | null>(null);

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
    const n = [prog, gig].map((v) => (v.trim() === "" ? 0 : Number(v)));
    if (n.some((v) => !Number.isFinite(v) || v < 0)) {
      setMsg(t("cfg.limiares"));
      return;
    }
    const mesesParado = Number(meses);
    if (!meses.trim() || !Number.isInteger(mesesParado) || mesesParado < 0 || mesesParado > 0xffffffff) {
      setMsg(t("cfg.mesesInvalido"));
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

  const campo = { display: "block", margin: "12px 0 4px", fontWeight: 600 } as const;
  return (
    <section>
      <h2>{t("cfg.titulo")}</h2>
      <label style={campo}>{t("cfg.tema")}</label>
      <select value={cfg.tema} onChange={(e) => tema(e.target.value)}>
        <option value="auto">{t("cfg.tema.auto")}</option>
        <option value="claro">{t("cfg.tema.claro")}</option>
        <option value="escuro">{t("cfg.tema.escuro")}</option>
      </select>

      <label style={campo}>{t("cfg.idioma")}</label>
      <select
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
      </select>

      <label style={campo}>{t("cfg.programa")}</label>
      <input value={prog} onChange={(e) => setProg(e.target.value)} inputMode="decimal" />
      <label style={campo}>{t("cfg.gigante")}</label>
      <input value={gig} onChange={(e) => setGig(e.target.value)} inputMode="decimal" />

      <label style={campo} htmlFor="meses-projeto">{t("cfg.mesesProjeto")}</label>
      <input id="meses-projeto" type="number" min={0} step={1} value={meses} onChange={(e) => setMeses(e.target.value)} />

      <label style={campo}>{t("cfg.ignoradas")}</label>
      <textarea rows={4} cols={60} placeholder={t("cfg.ignoradasEx")} value={ignoradas} onChange={(e) => setIgnoradas(e.target.value)} />
      <label style={campo}>{t("cfg.protegidos")}</label>
      <textarea rows={4} cols={60} value={protegidos} onChange={(e) => setProtegidos(e.target.value)} />

      <label style={{ ...campo, fontWeight: 400 }}>
        <input
          type="checkbox"
          checked={cfg.modo_seguro}
          onChange={(e) => setCfg({ ...cfg, modo_seguro: e.target.checked })}
        />{" "}
        {t("cfg.modoSeguro")}
      </label>

      <button onClick={salvar}>{t("cfg.salvar")}</button>
      {msg && <p role="status">{msg}</p>}
    </section>
  );
}
