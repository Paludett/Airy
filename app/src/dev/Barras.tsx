// galeria temporária (#138): 5 propostas de navegação (sem barra lateral). Só dev; removida após a escolha.
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { Command, History, ScanSearch, Settings, ShieldCheck, X } from "lucide-react";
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

/* 2. Dock de vidro embaixo; setas + Enter, 1/2/3 */
function V2({ tela, onTela }: P) {
  return (
    <>
      <div className="v2-selo"><Selo /></div>
      <nav className="vidro v2-dock">
        {ABAS.map((a) => <Item key={a.id} a={a} tela={tela} onTela={onTela} rotulo={false} />)}
      </nav>
    </>
  );
}

/* 3. Paleta de comandos (Ctrl+K) */
function V3({ tela, onTela }: P) {
  const { t } = useT();
  const [aberta, setAberta] = useState(false);
  const [sel, setSel] = useState(0);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { if (aberta) ref.current?.focus(); }, [aberta]);
  const abrir = () => { setSel(Math.max(0, ABAS.findIndex((a) => a.id === tela))); setAberta(true); };
  const ir = (i: number) => { onTela(ABAS[i].id); setAberta(false); };
  return (
    <>
      <header className="v3-topo">
        <span className="b-marca">limpa-pc</span>
        <Selo />
        <button className="v3-dica vidro" onClick={abrir} data-abrir-paleta aria-label="Abrir navegação (Ctrl+K)"><Command size={14} aria-hidden="true" />K</button>
      </header>
      {aberta && (
        <div className="v3-scrim" onClick={() => setAberta(false)}>
          <div ref={ref} tabIndex={-1} role="dialog" aria-label="Ir para" className="vidro v3-paleta" onClick={(e) => e.stopPropagation()}
            onKeyDown={(e) => {
              if (e.key === "Escape") setAberta(false);
              else if (e.key === "ArrowDown") setSel((sel + 1) % 3);
              else if (e.key === "ArrowUp") setSel((sel + 2) % 3);
              else if (e.key === "Enter") ir(sel);
            }}>
            <div className="v3-busca">Ir para…</div>
            {ABAS.map((a, i) => (
              <button key={a.id} className="b-item" aria-current={i === sel ? "true" : undefined} onMouseEnter={() => setSel(i)} onClick={() => ir(i)}>
                <a.Icone size={16} aria-hidden="true" />{t(a.chave)}
              </button>
            ))}
          </div>
        </div>
      )}
    </>
  );
}
V3.atalho = (e: React.KeyboardEvent<HTMLElement>, root: HTMLElement) => {
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); root.querySelector<HTMLButtonElement>("[data-abrir-paleta]")?.click(); }
};

/* 4. Fluxo único guiado; Histórico/Config em gavetas (H , Esc) */
function V4({ tela, onTela }: P) {
  const { t } = useT();
  const aberta = tela !== "varredura";
  const [ult, setUlt] = useState<Id>("historico");
  useEffect(() => { if (tela !== "varredura") setUlt(tela); }, [tela]);
  return (
    <>
      <header className="v4-topo">
        <span className="b-marca">limpa-pc</span>
        <Selo />
        <Item a={ABAS[1]} tela={tela} onTela={onTela} rotulo={false} />
        <Item a={ABAS[2]} tela={tela} onTela={onTela} rotulo={false} />
      </header>
      <div className={`v4-scrim ${aberta ? "on" : ""}`} onClick={() => onTela("varredura")} />
      <aside className={`vidro v4-gaveta ${aberta ? "on" : ""}`} aria-hidden={!aberta} onKeyDown={(e) => e.key === "Escape" && onTela("varredura")}>
        <button className="b-item" onClick={() => onTela("varredura")} aria-label="Fechar"><X size={16} />{t(ABAS.find((a) => a.id === ult)!.chave)}</button>
        <p>conteúdo da gaveta</p>
      </aside>
    </>
  );
}

/* 5. Órbita HUD: o núcleo abre os destinos em arco */
function V5({ tela, onTela }: P) {
  const [aberta, setAberta] = useState(false);
  const atual = ABAS.find((a) => a.id === tela)!;
  return (
    <div className={`v5 ${aberta ? "on" : ""}`} onKeyDown={(e) => e.key === "Escape" && setAberta(false)}>
      <Selo />
      <div className="v5-orbita">
        {ABAS.map((a, i) => (
          <button key={a.id} className="v5-no vidro" style={{ "--ang": `${-90 + i * 55}deg` } as CSSProperties} tabIndex={aberta ? 0 : -1}
            aria-current={tela === a.id ? "page" : undefined} aria-label={a.chave} title={a.id}
            onClick={() => { onTela(a.id); setAberta(false); }}>
            <a.Icone size={18} aria-hidden="true" />
          </button>
        ))}
        <button className="v5-nucleo vidro" aria-expanded={aberta} aria-label="Navegação" onClick={() => setAberta(!aberta)}>
          <atual.Icone size={20} aria-hidden="true" />
        </button>
      </div>
    </div>
  );
}

const VARS: { n: number; Comp: (p: P) => ReactNode; nome: string; leg: string; ref: [string, string][]; atalho?: (e: React.KeyboardEvent<HTMLElement>, r: HTMLElement) => void }[] = [
  { n: 1, Comp: V1, nome: "Pílula flutuante", leg: "Cápsula de vidro no topo com indicador deslizante; selo ao lado. Ctrl+1/2/3.", ref: [["HIG: Segmented controls", "https://developer.apple.com/design/human-interface-guidelines/segmented-controls"], ["HIG: Materials", "https://developer.apple.com/design/human-interface-guidelines/materials"], ["WWDC25 #284", "https://developer.apple.com/videos/play/wwdc2025/284"]] },
  { n: 2, Comp: V2, nome: "Dock embaixo", leg: "Dock de vidro com 3 ícones, realce suave; Tab/Enter.", ref: [["WWDC25 #323", "https://developer.apple.com/videos/play/wwdc2025/323/"], ["Apple Liquid Glass", "https://www.apple.com/newsroom/2025/06/apple-introduces-a-delightful-and-elegant-new-software-design/"], ["Material 3 navigation bar (SAP)", "https://www.sap.com/design-system/fiori-design-android/v26-4/components/m3-standard-components/navigation-bar/usage"]] },
  { n: 3, Comp: V3, nome: "Paleta Ctrl+K", leg: "Sem barra: dica «⌘K» visível; paleta com setas/Enter/Esc. Clique ou Ctrl+K.", ref: [["Superhuman", "https://blog.superhuman.com/how-to-build-a-remarkable-command-palette/"], ["Maggie Appleton", "https://maggieappleton.com/command-bar"], ["Retool", "https://retool.com/blog/designing-the-command-palette"]], atalho: V3.atalho },
  { n: 4, Comp: V4, nome: "Fluxo único + gavetas", leg: "Só a varredura; Histórico/Config em gaveta lateral (ícones no cabeçalho, Esc fecha).", ref: [["Material: side sheets", "https://m3.material.io/components/side-sheets/overview"], ["Windows CommandBar", "https://learn.microsoft.com/windows/apps/design/controls/command-bar"], ["M3 Expressive nav", "https://9to5google.com/2025/05/14/material-3-expressive-navigation/"]] },
  { n: 5, Comp: V5, nome: "Órbita HUD", leg: "Núcleo de vidro que abre os 3 destinos em arco, estilo holograma; Tab/Enter, Esc fecha.", ref: [["Pie menu", "https://en.wikipedia.org/wiki/Pie_menu"], ["NN/g: expandable menus", "https://www.nngroup.com/articles/expandable-menus/"], ["Radial menus", "https://lmjabreu.com/post/gesture-based-radial-menus"]] },
];

function Quadro({ n, Comp, nome, leg, ref: refs, atalho }: (typeof VARS)[number]) {
  const [tela, setTela] = useState<Id>("varredura");
  const { t } = useT();
  const raiz = useRef<HTMLDivElement>(null);
  const k = (e: React.KeyboardEvent<HTMLElement>) => {
    atalho?.(e, raiz.current!);
    if ((e.ctrlKey || e.metaKey) && "123".includes(e.key) && e.key.length === 1) { e.preventDefault(); setTela(ABAS[+e.key - 1].id); }
  };
  const conteudo = n === 4 ? t("nav.varredura") : t(ABAS.find((a) => a.id === tela)!.chave);
  return (
    <figure className="q">
      <figcaption><b>{n}. {nome}</b> — {leg}</figcaption>
      <div ref={raiz} className={`q-janela j${n}`} onKeyDown={k}>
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
      <header><h1>Navegação (#138): 5 propostas sem barra lateral</h1><button onClick={() => setEscuro(!escuro)}>{escuro ? "Claro" : "Escuro"}</button></header>
      <div className="grade">{VARS.map((v) => <Quadro key={v.n} {...v} />)}</div>
    </div>
  );
}

export default function Barras() {
  return <I18nProvider idioma="pt-BR"><Galeria /></I18nProvider>;
}
