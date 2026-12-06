import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Config } from "../bindings/Config";

const MB = 1024 * 1024;
const linhas = (t: string) => t.split("\n").map((s) => s.trim()).filter(Boolean);
const paraBytes = (mb: string) => (mb.trim() === "" ? null : Math.round(Number(mb) * MB));
const paraMb = (b: number | null) => (b === null ? "" : String(b / MB));

export function aplicarTema(tema: string) {
  document.documentElement.dataset.tema = tema;
}

export default function Configuracoes() {
  const [cfg, setCfg] = useState<Config | null>(null);
  const [ignoradas, setIgnoradas] = useState("");
  const [protegidos, setProtegidos] = useState("");
  const [prog, setProg] = useState("");
  const [gig, setGig] = useState("");
  const [msg, setMsg] = useState<string | null>(null);

  useEffect(() => {
    invoke<Config>("ler_config").then((c) => {
      setCfg(c);
      setIgnoradas(c.pastas_ignoradas.join("\n"));
      setProtegidos(c.protegidos.join("\n"));
      setProg(paraMb(c.min_programa));
      setGig(paraMb(c.min_gigante));
    });
  }, []);

  if (!cfg) return <p>Carregando…</p>;

  async function salvar() {
    if (!cfg) return;
    const n = [prog, gig].map((v) => (v.trim() === "" ? 0 : Number(v)));
    if (n.some((v) => !Number.isFinite(v) || v < 0)) {
      setMsg("Limiares precisam ser números em MB, maiores ou iguais a 0.");
      return;
    }
    const novo: Config = {
      ...cfg,
      pastas_ignoradas: linhas(ignoradas),
      protegidos: linhas(protegidos).map((s) => s.toLowerCase()),
      min_programa: paraBytes(prog),
      min_gigante: paraBytes(gig),
    };
    try {
      await invoke("salvar_config", { config: novo });
      setCfg(novo);
      setMsg("Salvo.");
    } catch (e) {
      setMsg(`Erro: ${String(e)}`);
    }
  }

  function tema(t: string) {
    // Tema vale na hora e persiste junto com o resto ao salvar.
    setCfg({ ...cfg!, tema: t });
    aplicarTema(t);
  }

  const campo = { display: "block", margin: "12px 0 4px", fontWeight: 600 } as const;
  return (
    <section>
      <h2>Configurações</h2>
      <label style={campo}>Tema</label>
      <select value={cfg.tema} onChange={(e) => tema(e.target.value)}>
        <option value="auto">Seguir o sistema</option>
        <option value="claro">Claro</option>
        <option value="escuro">Escuro</option>
      </select>

      <label style={campo}>Programa grande a partir de (MB, vazio = padrão)</label>
      <input value={prog} onChange={(e) => setProg(e.target.value)} inputMode="decimal" />
      <label style={campo}>Arquivo gigante a partir de (MB, vazio = padrão)</label>
      <input value={gig} onChange={(e) => setGig(e.target.value)} inputMode="decimal" />

      <label style={campo}>Pastas ignoradas pela varredura (uma por linha)</label>
      <textarea rows={4} cols={60} placeholder={"~/backup\nC:\\Users\\voce\\backup"} value={ignoradas} onChange={(e) => setIgnoradas(e.target.value)} />
      <label style={campo}>Protegidos extras (um por linha, "contém")</label>
      <textarea rows={4} cols={60} value={protegidos} onChange={(e) => setProtegidos(e.target.value)} />

      <label style={{ ...campo, fontWeight: 400 }}>
        <input
          type="checkbox"
          checked={cfg.modo_seguro}
          onChange={(e) => setCfg({ ...cfg, modo_seguro: e.target.checked })}
        />{" "}
        Modo seguro
      </label>

      <button onClick={salvar}>Salvar</button>
      {msg && <p role="status">{msg}</p>}
    </section>
  );
}
