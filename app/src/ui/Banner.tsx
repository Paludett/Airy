import type { ReactNode } from "react";
import { Info, OctagonAlert, TriangleAlert } from "lucide-react";

const TIPOS = {
  info: { Icone: Info, cor: "var(--info)" },
  aviso: { Icone: TriangleAlert, cor: "var(--revisar)" },
  perigo: { Icone: OctagonAlert, cor: "var(--perigo)" },
} as const;

export function Banner({ tipo, children }: { tipo: keyof typeof TIPOS; children: ReactNode }) {
  const { Icone, cor } = TIPOS[tipo];
  return (
    <div className="ui-banner" style={{ borderColor: cor }} role={tipo === "info" ? undefined : "alert"}>
      <Icone size={18} color={cor} aria-hidden="true" />
      <div>{children}</div>
    </div>
  );
}
