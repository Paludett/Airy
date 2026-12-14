// galeria temporária (#138): 5 variações da barra lateral. Só dev; removida após a escolha.
import { useState } from "react";
import { History, ScanSearch, Settings, ShieldCheck, PanelLeft } from "lucide-react";
import { I18nProvider, useT } from "../i18n";
import "./barras.css";

const ABAS = [
  { id: "varredura", chave: "nav.varredura", Icone: ScanSearch },
  { id: "historico", chave: "nav.historico", Icone: History },
  { id: "config", chave: "nav.config", Icone: Settings },
] as const;
type Id = (typeof ABAS)[number]["id"];

function Itens({ tela, onTela, rotulo = true, ativoClasse = "" }: { tela: Id; onTela: (i: Id) => void; rotulo?: boolean; ativoClasse?: string }) {
  const { t } = useT();
  return (
    <>
      {ABAS.map(({ id, chave, Icone }, i) => (
        <button key={id} className={`b-item ${ativoClasse}`} aria-current={tela === id ? "page" : undefined} aria-label={t(chave)} title={t(chave)} onClick={() => onTela(id)} style={{ "--i": i } as React.CSSProperties}>
          <Icone size={18} aria-hidden="true" />
          {rotulo && <span className="b-rot">{t(chave)}</span>}
        </button>
      ))}
    </>
  );
}

function Selo({ curto }: { curto?: boolean }) {
  const { t } = useT();
  return (
    <div className="b-selo" title={t("shell.seguro")}>
      <ShieldCheck size={16} aria-hidden="true" />
      {!curto && t("shell.seguro")}
    </div>
  );
}

const Marca = ({ curta }: { curta?: boolean }) => <div className="b-marca">{curta ? "L" : "limpa-pc"}</div>;

function V1({ tela, onTela }: P) {
  const [aberta, setAberta] = useState(false);
  return (
    <aside className={`b b1 vidro ${aberta ? "aberta" : ""}`}>
      <button className="b-item" aria-label="Recolher/expandir" aria-expanded={aberta} onClick={() => setAberta(!aberta)}><PanelLeft size={18} /></button>
      <Marca curta={!aberta} />
      <nav><Itens tela={tela} onTela={onTela} /></nav>
      <Selo curto={!aberta} />
    </aside>
  );
}
function V2({ tela, onTela }: P) {
  return (
    <aside className="b b2 vidro">
      <nav><Itens tela={tela} onTela={onTela} /></nav>
      <Selo curto />
    </aside>
  );
}
function V3({ tela, onTela }: P) {
  return (
    <aside className="b b3">
      <div className="b3-dock vidro"><nav><Itens tela={tela} onTela={onTela} /></nav></div>
      <Selo curto />
    </aside>
  );
}
function V4({ tela, onTela }: P) {
  const idx = ABAS.findIndex((a) => a.id === tela);
  return (
    <aside className="b b4 vidro" style={{ "--idx": idx } as React.CSSProperties}>
      <Marca />
      <nav><span className="b4-ind" aria-hidden="true" /><Itens tela={tela} onTela={onTela} /></nav>
      <Selo />
    </aside>
  );
}
function V5({ tela, onTela }: P) {
  return (
    <aside className="b b5 vidro">
      <Marca />
      <nav><Itens tela={tela} onTela={onTela} ativoClasse="hud" /></nav>
      <Selo />
    </aside>
  );
}
type P = { tela: Id; onTela: (i: Id) => void };

const VARS = [
  { n: 1, Comp: V1, nome: "Recolhível", leg: "Só ícones; botão expande para ícone + texto. Ganha espaço no 760×520.", ref: [["VS Code Activity Bar", "https://code.visualstudio.com/docs/getstarted/userinterface"], ["Material 3 Navigation rail", "https://m3.material.io/components/navigation-rail"]] },
  { n: 2, Comp: V2, nome: "Trilho flutuante", leg: "Pílula só de ícones, solta da borda, centrada. Rótulo no hover/foco.", ref: [["visionOS Ornaments", "https://developer.apple.com/design/human-interface-guidelines/ornaments"]] },
  { n: 3, Comp: V3, nome: "Dock vertical", leg: "Ícones que crescem sob o cursor, estilo dock.", ref: [["Apple HIG: Dock (macOS)", "https://support.apple.com/guide/mac-help/mchlp1119/mac"]] },
  { n: 4, Comp: V4, nome: "Indicador deslizante", leg: "Barra completa; a pílula ativa desliza entre as abas.", ref: [["Fluent NavigationView", "https://learn.microsoft.com/windows/apps/design/controls/navigationview"]] },
  { n: 5, Comp: V5, nome: "HUD / holograma", leg: "Linha de luz + cantos de mira na aba ativa, combina com o holograma (#125).", ref: [["visionOS (vidro/luz)", "https://developer.apple.com/design/human-interface-guidelines/designing-for-visionos"]] },
];

function Quadro({ n, Comp, nome, leg, ref: refs }: (typeof VARS)[number]) {
  const [tela, setTela] = useState<Id>("varredura");
  const { t } = useT();
  return (
    <figure className="q">
      <figcaption><b>{n}. {nome}</b> — {leg}</figcaption>
      <div className="q-janela">
        <Comp tela={tela} onTela={setTela} />
        <main className="q-conteudo"><h3>{t(ABAS.find((a) => a.id === tela)!.chave)}</h3><p>conteúdo da tela</p></main>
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
      <header><h1>Barras laterais (#138)</h1><button onClick={() => setEscuro(!escuro)}>{escuro ? "Claro" : "Escuro"}</button></header>
      <div className="grade">{VARS.map((v) => <Quadro key={v.n} {...v} />)}</div>
    </div>
  );
}

export default function Barras() {
  return <I18nProvider idioma="pt-BR"><Galeria /></I18nProvider>;
}
