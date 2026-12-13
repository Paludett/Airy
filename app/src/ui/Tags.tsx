import { Eye, Info, ShieldCheck, Trash2, TriangleAlert } from "lucide-react";
import { useT } from "../i18n";
import type { Destino } from "../bindings/Destino";
import type { Risco } from "../bindings/Risco";

const RISCOS = {
  Seguro: { Icone: ShieldCheck, chave: "res.seguro", cor: "var(--seguro)" },
  Revisar: { Icone: Eye, chave: "res.revisar", cor: "var(--revisar)" },
  Cuidado: { Icone: TriangleAlert, chave: "res.cuidado", cor: "var(--cuidado)" },
  Info: { Icone: Info, chave: "res.info", cor: "var(--info)" },
} as const;

/** Ícone + texto + cor: o risco nunca depende só da cor. Texto vem do i18n; `rotulo` sobrescreve. */
export function TagRisco({ risco, rotulo }: { risco: Risco; rotulo?: string }) {
  const { t } = useT();
  const { Icone, chave, cor } = RISCOS[risco];
  return (
    <span className="ui-tag" style={{ color: cor }}>
      <Icone size={14} aria-hidden="true" />
      {rotulo ?? t(chave)}
    </span>
  );
}

export function TagDestino({ destino, rotulo }: { destino: Destino; rotulo?: string }) {
  const { t } = useT();
  const definitivo = destino === "Definitivo";
  const Icone = definitivo ? TriangleAlert : Trash2;
  return (
    <span className="ui-tag" style={{ color: definitivo ? "var(--perigo)" : "var(--texto-2)" }}>
      <Icone size={14} aria-hidden="true" />
      {rotulo ?? t(definitivo ? "hist.excluido" : "conf.lixeira")}
    </span>
  );
}
