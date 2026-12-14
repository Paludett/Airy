import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Filtro } from "../bindings/Filtro";
import type { Registro } from "../bindings/Registro";
import { useT } from "../i18n";
import { formatarTamanho } from "../formato";
import { Lock } from "lucide-react";
import { Busca, Campo } from "../ui/Campos";
import { Painel } from "../ui/Painel";
import { TagDestino } from "../ui/Tags";
import "./historico.css";

// <input type="date"> dá "AAAA-MM-DD" local; "de" = 00:00, "até" = 23:59:59 desse dia.
const seg = (d: string, fim: boolean) =>
  d ? Math.floor(new Date(`${d}T${fim ? "23:59:59" : "00:00:00"}`).getTime() / 1000) : null;

// Histórico (#36): só manda o filtro; o arquivo é lido pelo backend.
export default function Historico() {
  const { t, idioma } = useT();
  const [de, setDe] = useState("");
  const [ate, setAte] = useState("");
  const [texto, setTexto] = useState("");
  const [regs, setRegs] = useState<Registro[] | null>(null);
  const [erro, setErro] = useState<string | null>(null);

  useEffect(() => {
    const filtro: Filtro = { desde: seg(de, false), ate: seg(ate, true), texto: texto.trim() || null };
    invoke<Registro[]>("listar_historico", { filtro }).then(
      (r) => {
        setRegs(r);
        setErro(null);
      },
      (e) => setErro(String(e)),
    );
  }, [de, ate, texto]);

  const filtrando = de !== "" || ate !== "" || texto.trim() !== "";
  return (
    <div className="hist">
      <h2>{t("hist.titulo")}</h2>
      <div className="hist-filtros">
        <Campo rotulo={t("hist.de")} type="date" value={de} onChange={(e) => setDe(e.target.value)} />
        <Campo rotulo={t("hist.ate")} type="date" value={ate} onChange={(e) => setAte(e.target.value)} />
        <Busca placeholder={t("hist.texto")} aria-label={t("hist.texto")} value={texto} onChange={(e) => setTexto(e.target.value)} />
      </div>
      {erro && <p role="alert">{t("app.erro", { e: erro })}</p>}
      {regs && regs.length === 0 && <p>{filtrando ? t("hist.nadaFiltro") : t("hist.nada")}</p>}
      {regs && regs.length > 0 && (
        <Painel className="hist-painel">
          <table className="hist-tabela">
            <thead>
              <tr>
                <th>{t("hist.data")}</th>
                <th>{t("hist.item")}</th>
                <th>{t("hist.caminhos")}</th>
                <th>{t("hist.destino")}</th>
                <th className="num hist-tam">{t("hist.recuperado")}</th>
              </tr>
            </thead>
            <tbody>
              {regs.map((r, i) => (
                <tr key={i}>
                  <td>{new Date(r.quando * 1000).toLocaleString(idioma)}</td>
                  <td>
                    {r.admin && <Lock size={14} aria-label={t("hist.adminTitulo")} className="hist-admin"><title>{t("hist.adminTitulo")}</title></Lock>}
                    {r.nome}
                  </td>
                  <td>
                    {r.caminhos.length === 0 ? (
                      "—"
                    ) : r.caminhos.length === 1 ? (
                      <code className="hist-cam">{r.caminhos[0]}</code>
                    ) : (
                      <details className="hist-cams">
                        <summary>
                          <code className="hist-cam">{r.caminhos[0]}</code> <span>+{r.caminhos.length - 1}</span>
                        </summary>
                        {r.caminhos.slice(1).map((c) => (
                          <div key={c}><code className="hist-cam">{c}</code></div>
                        ))}
                      </details>
                    )}
                  </td>
                  <td><TagDestino destino={r.destino} /></td>
                  <td className="num hist-tam">{formatarTamanho(r.recuperado)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </Painel>
      )}
    </div>
  );
}
