import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Filtro } from "../bindings/Filtro";
import type { Registro } from "../bindings/Registro";
import { useT } from "../i18n";

const mb = (b: number) =>
  b >= 1073741824 ? `${(b / 1073741824).toFixed(1)} GB` : `${(b / 1048576).toFixed(0)} MB`;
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
    <div>
      <h2>{t("hist.titulo")}</h2>
      <p>
        <label>
          {t("hist.de")} <input type="date" value={de} onChange={(e) => setDe(e.target.value)} />
        </label>{" "}
        <label>
          {t("hist.ate")} <input type="date" value={ate} onChange={(e) => setAte(e.target.value)} />
        </label>{" "}
        <input
          type="search"
          placeholder={t("hist.texto")}
          value={texto}
          onChange={(e) => setTexto(e.target.value)}
        />
      </p>
      {erro && <p role="alert">{t("app.erro", { e: erro })}</p>}
      {regs && regs.length === 0 && (
        <p>
          {filtrando
            ? t("hist.nadaFiltro")
            : t("hist.nada")}
        </p>
      )}
      {regs && regs.length > 0 && (
        <table>
          <thead>
            <tr>
              <th>{t("hist.data")}</th>
              <th>{t("hist.item")}</th>
              <th>{t("hist.caminhos")}</th>
              <th>{t("hist.destino")}</th>
              <th>{t("hist.recuperado")}</th>
            </tr>
          </thead>
          <tbody>
            {regs.map((r, i) => (
              <tr key={i}>
                <td>{new Date(r.quando * 1000).toLocaleString(idioma)}</td>
                <td>
                  {r.admin && <span title={t("hist.adminTitulo")}>🔒 </span>}
                  {r.nome}
                </td>
                <td>
                  {r.caminhos.length === 0
                    ? "—"
                    : r.caminhos.map((c) => (
                        <div key={c}>
                          <code>{c}</code>
                        </div>
                      ))}
                </td>
                <td>{r.destino === "Lixeira" ? t("conf.lixeira") : t("hist.excluido")}</td>
                <td>{mb(r.recuperado)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
