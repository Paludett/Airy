// galeria temporária (#138): 5 propostas de navegação (sem barra lateral). Só dev; removida após a escolha.
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { ArrowLeft, History, ScanSearch, Settings, ShieldCheck } from "lucide-react";
import { I18nProvider, useT } from "../i18n";
import "./barras.css";

const ABAS = [
  { id: "varredura", chave: "nav.varredura", Icone: ScanSearch },
  { id: "historico", chave: "nav.historico", Icone: History },
  { id: "config", chave: "nav.config", Icone: Settings },
] as const;
type Id = (typeof ABAS)[number]["id"];
type P = { tela: Id; onTela: (i: Id) => void };

function Selo({ curto }: { curto?: boolean }) {
  const { t } = useT();
  return (
    <div className="b-selo" title={t("shell.seguro")}>
      <ShieldCheck size={14} aria-hidden="true" />
      {!curto && t("shell.seguro")}
    </div>
  );
}

function Item({ a, tela, onTela, rotulo = true }: { a: (typeof ABAS)[number]; rotulo?: boolean } & P) {
  const { t } = useT();
  return (
    <button className="b-item" aria-current={tela === a.id ? "page" : undefined} aria-label={t(a.chave)} title={t(a.chave)} onClick={() => onTela(a.id)}>
      <a.Icone size={18} aria-hidden="true" />
      {rotulo && <span className="b-rot">{t(a.chave)}</span>}
    </button>
  );
}

/* 1. Pílula flutuante no topo; Ctrl+1/2/3 */
function V1({ tela, onTela }: P) {
  const idx = ABAS.findIndex((a) => a.id === tela);
  return (
    <>
      <header className="v1-topo">
        <nav className="vidro v1-pilula" style={{ "--idx": idx } as CSSProperties}>
          <span className="v1-ind" aria-hidden="true" />
          {ABAS.map((a) => <Item key={a.id} a={a} tela={tela} onTela={onTela} />)}
        </nav>
        <Selo />
      </header>
      <small className="dica">Ctrl+1/2/3 troca</small>
    </>
  );
}

/* 4. Fluxo único: Histórico/Config redirecionam para tela cheia, com «Voltar» (Esc / Alt+←) */
function V4({ tela, onTela }: P) {
  const { t } = useT();
  const atual = ABAS.find((a) => a.id === tela)!;
  const fora = tela !== "varredura";
  const voltar = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (fora) voltar.current?.focus(); }, [fora]);
  return (
    <header className="v4-topo" onKeyDown={(e) => (e.key === "Escape" || (e.altKey && e.key === "ArrowLeft")) && onTela("varredura")}>
      {fora ? (
        <>
          <button ref={voltar} className="b-item v4-voltar" onClick={() => onTela("varredura")}><ArrowLeft size={16} aria-hidden="true" />{t("nav.varredura")}</button>
          <h2 className="v4-titulo">{t(atual.chave)}</h2>
        </>
      ) : (
        <span className="b-marca">limpa-pc</span>
      )}
      <span className="v4-fim" />
      <Selo />
      {!fora && ABAS.slice(1).map((a) => <Item key={a.id} a={a} tela={tela} onTela={onTela} rotulo={false} />)}
    </header>
  );
}

const VARS: { n: number; Comp: (p: P) => ReactNode; nome: string; leg: string; ref: [string, string][]; atalho?: (e: React.KeyboardEvent<HTMLElement>, r: HTMLElement) => void }[] = [
  { n: 1, Comp: V1, nome: "Pílula flutuante", leg: "Cápsula de vidro no topo com indicador deslizante; selo ao lado. Ctrl+1/2/3.", ref: [["HIG: Segmented controls", "https://developer.apple.com/design/human-interface-guidelines/segmented-controls"], ["HIG: Materials", "https://developer.apple.com/design/human-interface-guidelines/materials"], ["WWDC25 #284", "https://developer.apple.com/videos/play/wwdc2025/284"]] },
  { n: 4, Comp: V4, nome: "Fluxo único + telas próprias", leg: "Só a varredura; ícones Histórico/Config no cabeçalho levam à tela cheia, com botão «‹ Varredura» (Esc ou Alt+← também).", ref: [["Windows: Back button / navigation", "https://learn.microsoft.com/windows/apps/design/basics/navigation-basics"], ["HIG: Navigation", "https://developer.apple.com/design/human-interface-guidelines/navigation-and-search"], ["Material: navigation (M3 Expressive)", "https://9to5google.com/2025/05/14/material-3-expressive-navigation/"]] },
];

function Quadro({ n, Comp, nome, leg, ref: refs }: (typeof VARS)[number]) {
  const [tela, setTela] = useState<Id>("varredura");
  const { t } = useT();
  const k = (e: React.KeyboardEvent<HTMLElement>) => {
    if ((e.ctrlKey || e.metaKey) && "123".includes(e.key) && e.key.length === 1) { e.preventDefault(); setTela(ABAS[+e.key - 1].id); }
  };
  const conteudo = t(ABAS.find((a) => a.id === tela)!.chave);
  return (
    <figure className="q">
      <figcaption><b>{n}. {nome}</b> — {leg}</figcaption>
      <div className={`q-janela j${n}`} onKeyDown={k}>
        <main className="q-conteudo"><h3>{conteudo}</h3><p>conteúdo da tela</p></main>
        <Comp tela={tela} onTela={setTela} />
      </div>
      <small>Refs: {refs.map(([r, u]) => <a key={u} href={u} target="_blank" rel="noreferrer">{r}</a>)}</small>
    </figure>
  );
}

function Galeria() {
  const [escuro, setEscuro] = useState(false);
  document.documentElement.dataset.tema = escuro ? "escuro" : "claro";
  return (
    <div className="galeria">
      <header><h1>Navegação (#138): 1 × 4 (finalistas)</h1><button onClick={() => setEscuro(!escuro)}>{escuro ? "Claro" : "Escuro"}</button></header>
      <div className="grade">{VARS.map((v) => <Quadro key={v.n} {...v} />)}</div>
    </div>
  );
}

export default function Barras() {
  return <I18nProvider idioma="pt-BR"><Galeria /></I18nProvider>;
}
