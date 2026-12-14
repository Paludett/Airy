import type { ReactNode } from "react";
import { History, ScanSearch, Settings, ShieldCheck } from "lucide-react";
import { Banner } from "./ui/Banner";
import { Marca } from "./ui/Marca";
import { useT } from "./i18n";
import "./shell.css";

export type Tela = "varredura" | "historico" | "config";

const ABAS = [
  { id: "varredura", chave: "nav.varredura", Icone: ScanSearch },
  { id: "historico", chave: "nav.historico", Icone: History },
  { id: "config", chave: "nav.config", Icone: Settings },
] as const;

export default function Shell({
  tela,
  onTela,
  modoSeguro,
  aviso,
  children,
}: {
  tela: Tela;
  onTela: (t: Tela) => void;
  modoSeguro: boolean;
  aviso: string | null;
  children: ReactNode;
}) {
  const { t } = useT();
  return (
    <div className="shell">
      <aside className="shell-lado vidro">
        <div className="shell-marca"><Marca /></div>
        <nav aria-label={t("shell.nav")}>
          {ABAS.map(({ id, chave, Icone }) => (
            <button
              key={id}
              className="shell-item"
              aria-current={tela === id ? "page" : undefined}
              onClick={() => onTela(id)}
            >
              <Icone size={18} aria-hidden="true" />
              {t(chave)}
            </button>
          ))}
        </nav>
        {modoSeguro && (
          <div className="shell-selo">
            <ShieldCheck size={16} aria-hidden="true" />
            {t("shell.seguro")}
          </div>
        )}
      </aside>
      <main className="shell-conteudo">
        {aviso && <Banner tipo="aviso">{aviso}</Banner>}
        {children}
      </main>
    </div>
  );
}
