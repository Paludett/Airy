import { useEffect, useRef, type ReactNode } from "react";
import { ArrowLeft, History, Settings, ShieldCheck } from "lucide-react";
import { Banner } from "./ui/Banner";
import { Marca } from "./ui/Marca";
import { useT } from "./i18n";
import "./shell.css";

export type Tela = "varredura" | "historico" | "config";

// destinos secundários: abrem em tela cheia, com «‹ Varredura» para voltar
const DESTINOS = [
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
  const fora = tela !== "varredura";
  const voltar = useRef<HTMLButtonElement>(null);

  // Esc ou Alt+← voltam à varredura; o foco vai ao botão ao entrar na tela
  useEffect(() => {
    if (!fora) return;
    voltar.current?.focus();
    const tecla = (e: KeyboardEvent) => {
      const alvo = e.target as HTMLElement | null;
      if (e.defaultPrevented || alvo?.closest("input, select, textarea, [contenteditable]")) return;
      if (e.key === "Escape" || (e.altKey && e.key === "ArrowLeft")) onTela("varredura");
    };
    window.addEventListener("keydown", tecla);
    return () => window.removeEventListener("keydown", tecla);
  }, [fora, onTela]);

  return (
    <div className="shell">
      <header className="shell-topo">
        {fora ? (
          <button ref={voltar} className="shell-voltar" onClick={() => onTela("varredura")}>
            <ArrowLeft size={16} aria-hidden="true" />
            {t("nav.varredura")}
          </button>
        ) : (
          <span className="shell-marca"><Marca /></span>
        )}
        <span className="shell-fim" />
        {modoSeguro && (
          <div className="shell-selo">
            <ShieldCheck size={16} aria-hidden="true" />
            {t("shell.seguro")}
          </div>
        )}
        {!fora && (
          <nav className="shell-acoes" aria-label={t("shell.nav")}>
            {DESTINOS.map(({ id, chave, Icone }) => (
              <button key={id} className="shell-icone" aria-label={t(chave)} title={t(chave)} onClick={() => onTela(id)}>
                <Icone size={18} aria-hidden="true" />
              </button>
            ))}
          </nav>
        )}
      </header>
      <main className="shell-conteudo">
        {aviso && <Banner tipo="aviso">{aviso}</Banner>}
        {children}
      </main>
    </div>
  );
}
