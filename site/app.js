// Landing do Airy: idioma, tema, CTAs por release, hero holo→mock, abas, copiar. Sem rastreio, sem CDN.
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const raiz = document.documentElement, reduz = matchMedia("(prefers-reduced-motion:reduce)").matches;
let lang = "pt";
const t = (pt, en) => (lang === "en" ? en : pt);

/* ---------- idioma ---------- */
const EN = {
  pular: "Skip to content", "nav.como": "How it works", "nav.so": "Systems", tema: "Toggle theme", holo: "Particle hologram of a computer",
  h1a: "Give your PC", h1b: "some air.", lede: "Old caches, stale builds and forgotten <code>node_modules</code> go. What you use stays.",
  "micro.a": "Free and open source.", "micro.b": "Nothing leaves your PC.",
  tabs: "The 4 steps", janela: "App window (sample data)", "t.1": "Scan", "t.2": "Review", "t.3": "Confirm", "t.4": "Recycle bin and history",
  "m.modo": "Safe mode", "m.achados": "found so far", "m.prog": "Scan",
  "s.caches": "Caches and temp files", "s.prog": "Large and unused programs", "s.proj": "Projects (node_modules, target)", "s.down": "Old downloads", "s.proj2": "Projects",
  "m.buscar": "Search by name", "m.riscos": "All risks", "b.seguro": "safe", "b.atencao": "review", "b.cuidado": "careful", "b.info": "info",
  r1: "Browser cache", r2: "npm cache", r3: "node_modules of old-site", r3d: "last used: 14 months ago", r4: "Optimization Assistant Pro", r4d: "pre-installed · unused for 9 months", r5: "Installer downloaded in 2022",
  "m.sel": "3 items selected", "m.exportar": "Export report and script", "m.revisar": "Review cleanup",
  "m.resumo": "Cleanup summary", "m.nada": "Nothing has been deleted yet.", "m.total": "Total space to free:", "m.nlix": "3 to the Recycle bin", "m.ndef": "0 permanent deletion", "m.nadm": "0 as administrator",
  "m.pt": "Permanent deletion: only with an extra confirmation", "m.cta": "Move 3 to the Recycle bin",
  "m.hist": "History", "h.data": "Date", "h.item": "Item", "h.dest": "Destination", "h.rec": "Recovered", "h.d1": "today, 2:02 pm", "h.d2": "yesterday, 7:40 pm", "h.i3": "build folder of test-project", "h.lix": "Recycle bin",
  "m.exemplo": "Sample data.",
  "cmp.h": "Where Airy", "cmp.h2": "thinks differently", "cmp.cap": "Comparison between Airy and a typical cleaner", "cmp.c0": "Capability", "cmp.c2": "Typical cleaner",
  "cmp.r1": "Shows before deleting", "cmp.a1": "Always, with risk per item", "cmp.b1": "Varies",
  "cmp.r2": "Where the file goes", "cmp.a2": "Recycle bin by default", "cmp.b2": "Direct deletion",
  "cmp.r3": "Your data", "cmp.a3": "Stay on your PC", "cmp.b3": "Depends",
  "cmp.r4": "Drivers and runtimes", "cmp.a4": "Protected", "cmp.b4": "Sometimes listed",
  "cmp.r5": "Script to review", "cmp.a5": ".sh / .ps1, commented out", "cmp.b5": "Rare",
  "rec.h": "What Airy finds", "rec.h2": "on a dev PC",
  "c1.t": "Risk per item", "c1.d": "Safe, review, careful or info. Drivers and runtimes stay out.", exemplo: "Example",
  "c2.t": "Recycle bin first", "c2.d": "Goes to the Recycle bin. In Safe mode, scan only.",
  "c3.t": "Protected", "c3.d": "Steam and performance apps never show up.",
  "c4.t": "Dev projects", "c4.d": "Old <code>node_modules</code> and <code>target/</code>, with last-used date.",
  "c5.t": "History", "c5.d": "Every cleanup is logged.", "c6.t": "100% local", "c6.d": "No telemetry, no account.",
  "rv.h": "Review first,", "rv.h2": "in plain text", "rv.so": "System", "rv.copiar": "Copy",
  "so.h": "One core,", "so.h2": "three systems", "dg.t": "Diagram: one Rust core for three systems", "dg.d": "The app and the CLI use the same airy-core, which talks to Windows, Linux and macOS through a common interface.", "dg.app": "App (Tauri)", "dg.cli": "CLI (report only)", "dg.core": "Rust · rules, risk, allowlist",
  "so.cap": "What changes per system", "so.c0": "Item", "so.r1": "Programs", "so.r2": "System", "so.r3": "Elevation", "so.r4": "Script",
  "so.w1": "Win32 and AppX", "so.l1": "System and Flatpak", "so.m1": ".app bundles",
  "so.w2": "Windows.old, WinSxS, VSS", "so.l2": "APT, DNF, Pacman, journal", "so.m2": "Homebrew, Xcode, iOS",
  "so.w3": "UAC per action", "so.l3": "Password per action", "so.m3": "Password per action",
  "op.h": "Read the code", "op.h2": "that deletes files", "op.mit": "free license", "op.est": "stars on GitHub", "op.rust": "shared by the app and the CLI", "fato.a": "Lighter,", "fato.b": "your way.", "fato.p": "Tick what can go and free it. The space comes back right away, and changing your mind is one click: everything goes through the Recycle bin.",
  "z.rot": "Free on SSD", "z.l": "What can go (example)", "z.i1": "7 projects not opened in months", "z.i2": "3 stalled Rust projects", "z.n3": "Docker: build cache", "z.i3": "comes back on the next build", "z.n4": "npm cache", "z.i4": "comes back on the next install", "z.back": "space already back", "z.undo": "Undo",
  "rv.p": "The app exports the script; nothing runs until you remove the #.", "op.d1": "No need to touch the code: in Settings, adjust", "op.d2": "Extra protected", "op.d3": "and", "op.d4": "Folders ignored by the scan", "op.gh": "view the repository", "op.l1": "the only place that removes files", "op.l2": "what must never be touched",
  "faq.h": "Before", "faq.h2": "you download",
  q1: "Can it delete something important?", a1: "Only what you tick and confirm. By default, everything goes to the Recycle bin.",
  q2: "Can I undo it?", a2: "Yes. While it's in the Recycle bin, restore it from there like any file. Permanent deletion only exists for what regenerates on its own, like caches and builds, and asks for one more confirmation.",
  q3: "What does it never touch?", a3: "Drivers, runtimes, Steam and performance apps never make the list. To protect something else, use Extra protected in Settings.",
  q4: "Does it need administrator rights?", a4: "No. Only the action that requires it asks for a password or UAC, when you run it.",
  q5: "Does it send anything to the internet?", a5: "Nothing of yours. The only connection is the check for the latest version on GitHub.",
  q6: "Why does the system warn on first launch?", a6: "The installer isn't signed yet, so the system doesn't recognize the author. The code is open on GitHub for anyone to check. To open it:",
  "ps.wt": "Windows protected your PC", "ps.wi": "More info", "ps.wr": "Run anyway", "ps.wn": "Don't run", "ps.w1": "Click <b>More info</b>.", "ps.w2": "Then <b>Run anyway</b>.",
  "ps.mt": "System Settings", "ps.mp": "Privacy &amp; Security", "ps.mb": "Battery", "ps.mo": "Open Anyway", "ps.m1": "Open <b>System Settings</b> → <b>Privacy &amp; Security</b>.", "ps.m2": "Scroll to the notice and click <b>Open Anyway</b>.", "ps.mold": "Before macOS 15: right-click the app → <b>Open</b> → <b>Open</b>.",
  "dl.h": "Install", "dl.h2": "on your system", "dl.src": "Build from source", "dg.cli2": "report only", "dg.usa": "use", "dg.roda": "runs on", "dl.lin": "Make it executable (<code>chmod +x Airy_*.AppImage</code>) and run it. Don't open it with the Disks app.", "dl.pc": "Airy runs on a computer. Open this page on your PC to download.", "ver.a": "View full script", "ver.b": "Show less",
  "fim.a": "See how much space", "fim.b": "comes back to you.", "ft.d": "Open source (MIT), no telemetry.", "ft.proj": "Project", "ft.legal": "Legal", "ft.lic": "MIT license", "ft.ds": "Design system",
};
const PT_TITLE = "Airy · Dê ar ao seu PC.", EN_TITLE = "Airy · Give your PC some air.";
$$("[data-i18n]").forEach((e) => (e.dataset.pt = e.innerHTML));
$$("[data-i18n-aria]").forEach((e) => (e.dataset.ptAria = e.getAttribute("aria-label")));
$$("[data-num]").forEach((e) => (e.dataset.n = e.textContent));
function aplicaLang(l) {
  lang = l;
  raiz.lang = l === "en" ? "en" : "pt-BR";
  $$("[data-i18n]").forEach((e) => { const k = e.dataset.i18n; e.innerHTML = l === "en" && EN[k] !== undefined ? EN[k] : e.dataset.pt; });
  $$("[data-i18n-aria]").forEach((e) => { const k = e.dataset.i18nAria; e.setAttribute("aria-label", l === "en" && EN[k] ? EN[k] : e.dataset.ptAria); });
  zeroRepinta();
  $$("[data-num]").forEach((e) => (e.textContent = l === "en" ? e.dataset.n : e.dataset.n.replace(".", ",")));
  $$("[data-label-en]").forEach((e) => { e.dataset.labelPt ??= e.dataset.label; e.dataset.label = l === "en" ? e.dataset.labelEn : e.dataset.labelPt; });
  $("[data-lang-rotulo]").textContent = l === "en" ? "PT" : "EN";
  $("[data-lang]").setAttribute("aria-label", l === "en" ? "PT Português" : "EN English");
  document.title = l === "en" ? EN_TITLE : PT_TITLE;
  pintaEstado();
}
$("[data-lang]").addEventListener("click", () => { const l = lang === "en" ? "pt" : "en"; localStorage.setItem("airy-lang", l); aplicaLang(l); });

/* ---------- API do GitHub: release e estrelas (mesmo host da CSP) ---------- */
const OS_LABEL = { windows: "Windows", linux: "Linux", macos: "macOS" };
const EXT = { windows: [[/\.exe$/i, ".exe"], [/\.msi$/i, ".msi"]], linux: [[/\.AppImage$/i, "AppImage"], [/\.deb$/i, ".deb"]], macos: [[/\.dmg$/i, ".dmg"]] };
const ua = (navigator.userAgentData?.platform || navigator.platform || "") + " " + navigator.userAgent;
const movel = navigator.userAgentData?.mobile || /android|iphone|ipad|ipod/i.test(ua) || (/mac/i.test(ua) && navigator.maxTouchPoints > 1);
const meuSO = movel ? null : /win/i.test(ua) ? "windows" : /mac|iphone|ipad/i.test(ua) ? "macos" : /linux|x11|cros/i.test(ua) && !/android/i.test(ua) ? "linux" : null;
let release = null; // {tag, data, assets} ou null
const fmtMB = (b) => (b / 1048576).toFixed(1).replace(lang === "en" ? "," : ".", lang === "en" ? "." : ",") + " MB";
function ativoDoSO(os) { for (const [re] of EXT[os]) { const a = release?.assets.find((x) => re.test(x.name)); if (a) return a; } return null; }
const osIcon = { windows: "windows", linux: "linux", macos: "apple" };
const logo = (os, n = 16) => `<svg class="ic os" width="${n}" height="${n}" aria-hidden="true"><use href="#os-${osIcon[os]}"/></svg>`;
const RELEASES = "https://github.com/Paludett/Airy/releases/latest";
function pintaEstado() {
  const nome = meuSO ? OS_LABEL[meuSO] : null, ativo = release && meuSO ? ativoDoSO(meuSO) : null;
  $$("[data-cta]").forEach((el) => {
    const txt = $("[data-cta-txt]", el);
    if (el.dataset.cta === "secundario") { el.href = "https://github.com/Paludett/Airy"; txt.textContent = release ? t("Ver no GitHub", "View on GitHub") : t("Acompanhar no GitHub", "Follow on GitHub"); }
    else {
      el.href = movel ? "#download" : ativo ? ativo.browser_download_url : RELEASES;
      if (movel) { el.removeAttribute("target"); txt.textContent = t("Ver downloads", "See downloads"); return; }
      txt.textContent = nome && !el.hasAttribute("data-curto") ? t(`Baixar para ${nome}`, `Download for ${nome}`) : el.hasAttribute("data-curto") ? t("Baixar", "Download") : t("Baixar o Airy", "Download Airy");
    }
  });
  const mais = $("[data-mais]");
  if (mais && meuSO) {
    const outros = ["windows", "linux", "macos"].filter((o) => o !== meuSO);
    mais.innerHTML = `${t("Também para", "Also for")} ` + outros.map((o) => `<a href="#download">${logo(o, 14)} ${OS_LABEL[o]}</a>`).join(" ");
  }
  const est = $("[data-dl-estado]");
  est.hidden = !release;
  if (release) est.textContent = t(`Versão ${release.tag}${release.data ? ", " + release.data : ""}`, `Version ${release.tag}${release.data ? ", " + release.data : ""}`);
  $$("[data-os]").forEach((c) => {
    c.classList.toggle("sugerido", c.dataset.os === meuSO);
    const box = $("[data-links]", c); box.replaceChildren();
    const achados = release ? EXT[c.dataset.os].map(([re, rot]) => [release.assets.find((x) => re.test(x.name)), rot]).filter(([a]) => a) : [];
    const mk = (href, txt) => { const b = document.createElement("a"); b.className = "btn"; b.href = href; b.rel = "noopener noreferrer"; b.target = "_blank"; b.innerHTML = '<svg class="ic" width="16" height="16" aria-hidden="true"><use href="#os-download"/></svg>'; b.append(txt); box.append(b); };
    if (!achados.length) return mk(RELEASES, t("Baixar", "Download"));
    for (const [a, rot] of achados) mk(a.browser_download_url, `${rot} · ${fmtMB(a.size)}`);
  });
}
const api = (p) => fetch("https://api.github.com/repos/Paludett/Airy" + p, { headers: { Accept: "application/vnd.github+json" } }).then((r) => (r.ok ? r.json() : null)).catch(() => null);
// /releases?per_page=5 devolve 200 com [] quando não há release (o /latest daria 404 no console)
Promise.all([api(""), api("/releases?per_page=5")]).then(([repo, lista]) => {
  const rel = Array.isArray(lista) ? lista.find((r) => !r.draft && !r.prerelease) : null;
  if (repo && repo.stargazers_count > 0) {
    const n = new Intl.NumberFormat(lang === "en" ? "en" : "pt-BR", { notation: "compact" }).format(repo.stargazers_count);
    $$("[data-stars-n],[data-stars-n2]").forEach((e) => (e.textContent = n));
    $("[data-stars]").hidden = false; $("[data-stars-card]").hidden = false;
  }
  if (rel && rel.assets?.length) {
    release = { tag: rel.tag_name, assets: rel.assets, data: rel.published_at ? new Date(rel.published_at).toLocaleDateString(lang === "en" ? "en" : "pt-BR", { day: "numeric", month: "short", year: "numeric" }) : "" };
  }
  pintaEstado();
});

/* ---------- abas acessíveis (setas, Home/End); no mock: cascata com altura fluida e pílula deslizante ---------- */
const janela = $(".janela.app");
const espera = (an) => an.finished.catch(() => {});
const EASE = { out: "cubic-bezier(.2,.8,.2,1)", in: "cubic-bezier(.5,0,.75,0)" };
const blocos = (p) => $$(".big,.bar,.filtros,.grp,li,tr,.perigo,.rodape", p);
function alturaFluida(fn, dur) {
  const h0 = janela.offsetHeight; fn(); const h1 = janela.offsetHeight;
  if (h0 !== h1) janela.animate([{ height: h0 + "px" }, { height: h1 + "px" }], { duration: dur, easing: EASE.out });
}
$$("[role=tablist]").forEach((lista) => {
  const abas = $$("[role=tab]", lista), mock = lista.dataset.tabs === "mock";
  const painel = (a) => $("#" + a.getAttribute("aria-controls"));
  let atual = abas.find((x) => x.getAttribute("aria-selected") === "true"), alvo = atual, ocupado = false, ind;
  const marcar = (p) => abas.forEach((x) => { const on = x === p; x.setAttribute("aria-selected", on); x.tabIndex = on ? 0 : -1; });
  const pos = (x) => ({ left: x.offsetLeft + "px", top: x.offsetTop + "px", width: x.offsetWidth + "px", height: x.offsetHeight + "px" });
  if (mock) {
    ind = document.createElement("span"); ind.className = "ind"; ind.setAttribute("aria-hidden", "true"); lista.prepend(ind);
    const fixa = () => Object.assign(ind.style, pos(atual));
    fixa(); addEventListener("resize", fixa); document.fonts?.ready.then(fixa);
  }
  async function trocar(de, para) {
    const velho = painel(de), novo = painel(para);
    ind.animate([pos(de), pos(para)], { duration: 420, easing: EASE.out }); Object.assign(ind.style, pos(para));
    const sai = blocos(velho);
    await Promise.all(sai.map((e, i) => espera(e.animate([{ opacity: 1, transform: "none" }, { opacity: 0, transform: "translateY(-6px)" }], { duration: 130, delay: Math.min(i, 6) * 10, easing: EASE.in, fill: "forwards" }))));
    alturaFluida(() => { velho.hidden = true; novo.hidden = false; }, 420);
    sai.forEach((e) => e.getAnimations().forEach((an) => an.cancel()));
    await Promise.all(blocos(novo).map((e, i) => espera(e.animate([{ opacity: 0, transform: "translateY(12px)", filter: "blur(3px)" }, { opacity: 1, transform: "none", filter: "blur(0)" }], { duration: 420, delay: Math.min(i, 10) * 34, easing: EASE.out, fill: "backwards" }))));
  }
  async function ir(a, foco) {
    alvo = a; if (foco) a.focus();
    if (ocupado) return; // fila: segue para o último clique
    ocupado = true;
    while (alvo !== atual) {
      const de = atual, para = alvo; atual = para; marcar(para);
      if (mock && !reduz) { try { await trocar(de, para); } catch { /* cai no estado final abaixo */ } }
      else if (mock) Object.assign(ind.style, pos(para));
      abas.forEach((x) => { painel(x).hidden = x !== para; });
    }
    ocupado = false;
  }
  abas.forEach((a, i) => {
    a.addEventListener("click", () => ir(a));
    a.addEventListener("keydown", (e) => {
      const k = { ArrowRight: i + 1, ArrowLeft: i - 1, Home: 0, End: abas.length - 1 }[e.key];
      if (k === undefined) return;
      e.preventDefault(); ir(abas[(k + abas.length) % abas.length], true);
    });
  });
});

/* ---------- copiar script ---------- */
$("[data-copiar]").addEventListener("click", async () => {
  const code = $("[role=tabpanel]:not([hidden]) code", $(".code-w")), rot = $("[data-copiar-txt]");
  try { await navigator.clipboard.writeText(code.textContent); rot.textContent = t("Copiado", "Copied"); }
  catch { const r = document.createRange(); r.selectNodeContents(code); getSelection().removeAllRanges(); getSelection().addRange(r); rot.textContent = t("Selecionado: Ctrl+C", "Selected: Ctrl+C"); }
  setTimeout(() => (rot.textContent = t("Copiar", "Copy")), 2000);
});

/* ---------- mídia opcional: só entra se o arquivo existir (ver site/README.md) ---------- */
// extras.json diz quais arquivos opcionais existem (evita 404 no console): lixeira: true | ilustracao: "webp" | "svg"
fetch("assets/extras.json").then((r) => (r.ok ? r.json() : {})).catch(() => ({})).then((ex) => {
  const box = $("[data-midia=lixeira]");
  if (ex.lixeira && box) {
    const v = document.createElement("video"); v.muted = true; v.loop = true; v.playsInline = true; v.preload = "none"; v.poster = "assets/lixeira.jpg";
    v.setAttribute("aria-label", t("Um item indo para a Lixeira do sistema", "An item moving to the system Recycle bin"));
    for (const [f, tipo] of [["webm", "video/webm"], ["mp4", "video/mp4"]]) { const s = document.createElement("source"); s.src = `assets/lixeira.${f}`; s.type = tipo; v.append(s); }
    box.replaceChildren(v);
    if (!reduz) new IntersectionObserver((es) => es.forEach((e) => (e.isIntersecting ? v.play().catch(() => {}) : v.pause()))).observe(v); else v.controls = true;
  }
  const ilu = $("[data-ilu]");
  if (ex.ilustracao && ilu) { const i = new Image(); i.src = `assets/ilustracao-lixeira.${ex.ilustracao}`; i.alt = ""; i.loading = "lazy"; i.width = 1600; i.height = 600; ilu.append(i); }
});

/* ---------- revelar ao entrar (conteúdo visível sem JS) ---------- */
if (!reduz) {
  $$(".card,.faq details,.dl").forEach((e) => e.classList.add("reveal"));
  const io = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && e.target.classList.add("on")), { threshold: 0.1 });
  $$(".reveal").forEach((e) => io.observe(e));
}

/* ---------- holo: poster 2D (fallback) + three.js sob demanda; no fim do scroll o holo "abre" o mock ---------- */
const stage = $(".hs"), heroIn = $(".hero-in"), canvas = $("[data-holo]"), wrap = $("[data-holo-wrap]"), mock = $("[data-mock]");
const temWebGL = () => { try { return !!document.createElement("canvas").getContext("webgl"); } catch { return false; } };
const usaHolo = !reduz && temWebGL() && innerWidth >= 860; // celular: poster + mock direto
let prog = usaHolo ? 0 : 1, holo3d = null;
function poster() {
  const x = canvas.getContext("2d"), W = canvas.width, H = canvas.height, P = [];
  const rect = (x0, y0, x1, y1, n) => { const w = x1 - x0, h = y1 - y0; for (let i = 0; i < n; i++) { const p = (w + h) * 2 * i / n; let X, Y; if (p < w) { X = x0 + p; Y = y0; } else if (p < w + h) { X = x1; Y = y0 + p - w; } else if (p < 2 * w + h) { X = x1 - (p - w - h); Y = y1; } else { X = x0; Y = y1 - (p - 2 * w - h); } P.push([X, Y]); } };
  rect(120, 70, 520, 330, 320); rect(140, 90, 500, 310, 220); rect(290, 330, 350, 400, 40); rect(220, 400, 420, 415, 80);
  const suj = P.map((_, i) => ((i * 2654435761) >>> 0) % 100 < 45);
  return () => {
    const cs = getComputedStyle(raiz), a = cs.getPropertyValue("--holo-base").trim() || cs.getPropertyValue("--ma").trim(), b = cs.getPropertyValue("--holo-acento").trim() || cs.getPropertyValue("--mb").trim();
    x.clearRect(0, 0, W, H);
    P.forEach((p, i) => { const s = suj[i] && prog < 1; x.globalAlpha = s ? 0.5 * (1 - prog) + 0.15 : 0.85; x.fillStyle = s ? "#888" : i % 2 ? a : b; x.beginPath(); x.arc(p[0] + (s ? (i % 7 - 3) * 2 * (1 - prog) : 0), p[1] - (s ? prog * 60 : 0), s ? 2.2 : 1.7, 0, 7); x.fill(); });
  };
}
const desenha2d = poster(); if (usaHolo) canvas.hidden = true; else desenha2d();
raiz.addEventListener("tema", () => { desenha2d(); holo3d?.tema(); });
if (usaHolo) {
  raiz.classList.add("holo-on");
  const clamp = (v) => Math.min(1, Math.max(0, v));
  const aoRolar = () => {
    const r = stage.getBoundingClientRect(), total = Math.max(stage.offsetHeight - innerHeight, 1), p = clamp(-r.top / total);
    const abre = clamp((p - 0.5) / 0.3); // 0.5–0.8: holo some e o mock entra
    const s1 = clamp(p / 0.35), some = clamp((p - 0.15) / 0.25);
    stage.style.setProperty("--holo", 1 - abre); stage.style.setProperty("--mock", abre); stage.style.setProperty("--hx", 1 - s1);
    stage.style.setProperty("--hero", 1 - some); stage.style.setProperty("--hero-y", some);
    heroIn.inert = some > 0.6;
    mock.classList.toggle("vivo", abre > 0.6);
    prog = clamp(p / 0.45);
    if (holo3d) holo3d.progresso(0.2 + 0.8 * prog); else if (!canvas.hidden) desenha2d();
  };
  addEventListener("scroll", aoRolar, { passive: true }); addEventListener("resize", aoRolar); aoRolar();
  const ioh = new IntersectionObserver(async (es) => {
    const vis = es[0].isIntersecting;
    if (holo3d) return holo3d.pausa(!vis);
    if (!vis) return;
    try {
      const { montar } = await import("./assets/holo3d.js?v=" + (raiz.dataset.v || ""));
      holo3d = montar(wrap, false, () => { holo3d?.dispose(); holo3d = null; canvas.hidden = false; desenha2d(); });
      canvas.hidden = true; aoRolar();
    } catch { canvas.hidden = false; desenha2d(); }
  });
  ioh.observe(stage);
}

/* FAQ: abre/fecha com altura animada (o vizinho da linha acompanha) */
$$(".faq details").forEach((d) => {
  const sm = $("summary", d), p = $(".o-r", d); let busy = false;
  sm.addEventListener("click", (e) => {
    if (reduz) return;
    e.preventDefault(); if (busy) return; busy = true;
    const abre = !d.open, o = { duration: 300, easing: EASE.out };
    if (abre) d.open = true;
    const h = p.offsetHeight, pb = getComputedStyle(p).paddingBottom;
    const k = [{ height: "0px", paddingBottom: "0px", opacity: 0 }, { height: h + "px", paddingBottom: pb, opacity: 1 }];
    d.classList.toggle("aberto", abre);
    p.animate(abre ? k : k.reverse(), o).finished.catch(() => {}).then(() => { if (!abre) d.open = false; busy = false; });
  });
});


/* ---------- "Mais leve, do seu jeito": liberar solta bolhas de ar, vai para a Lixeira, Desfazer volta; a demonstração roda uma vez ---------- */
let zeroRepinta = () => {};
{
  const card = $("[data-zero]"), itens = $$(".o5-lista li:not([data-lix])", card), caixas = $$("input", card);
  const lix = $("[data-lix]", card), lixN = $("[data-lix-n]", card), livre = $("[data-livre]", card), delta = $("[data-delta]", card);
  const sel = $("[data-sel]", card), rot = $("[data-rot]", card), bLib = $("[data-liberar]", card), bDes = $("[data-desfazer]", card), aviso = $("[data-anuncio]", card);
  const LIVRE = 18, PADRAO = caixas.map((c) => c.checked), cv = $("canvas", card), g = cv.getContext("2d");
  const gb = (n) => n.toLocaleString(lang === "en" ? "en-US" : "pt-BR", { minimumFractionDigits: 1, maximumFractionDigits: 1 });
  const eo = (k) => 1 - Math.pow(1 - k, 3), vals = new WeakMap();
  const conta = (el, ate, suave) => {
    const de = vals.get(el) ?? ate; vals.set(el, ate); const id = (el._raf = (el._raf || 0) + 1);
    if (reduz || !suave || de === ate) { el.textContent = gb(ate); return; }
    const t0 = performance.now(), q = (now) => { if (el._raf !== id) return; const k = Math.min((now - t0) / 650, 1); el.textContent = gb(de + (ate - de) * eo(k)); if (k < 1) requestAnimationFrame(q); };
    requestAnimationFrame(q);
  };
  const pausa = (ms) => new Promise((r) => setTimeout(r, reduz ? 0 : ms));
  let foi = [], ocupado = false, anim = 0;
  const marcado = () => caixas.filter((c, i) => c.checked && !foi.includes(i)).reduce((x, c) => x + +c.value, 0);
  const liberado = () => foi.reduce((x, i) => x + +caixas[i].value, 0);
  function pinta(suave = true) {
    const m = marcado(), l = liberado();
    itens.forEach((li, i) => { $("[data-sz]", li).textContent = gb(+caixas[i].value) + " GB"; });
    bLib.disabled = m === 0 || ocupado; rot.textContent = m ? t("Liberar ", "Free ") : t("Nada marcado", "Nothing ticked");
    sel.hidden = !m; sel.textContent = m ? gb(m) + " GB" : "";
    conta(livre, LIVRE + l, suave);
    delta.textContent = l ? `+${gb(l)} GB` : ""; delta.classList.toggle("on", l > 0);
    lixN.textContent = foi.length === 1 ? t("1 item na Lixeira", "1 item in the Recycle bin") : t(`${foi.length} itens na Lixeira`, `${foi.length} items in the Recycle bin`);
  }
  zeroRepinta = () => pinta(false);
  caixas.forEach((c) => c.addEventListener("change", () => pinta()));
  function bolhas(rows) {
    if (reduz || !rows.length) return;
    const r = card.getBoundingClientRect(), dpr = Math.min(devicePixelRatio || 1, 2);
    cv.width = r.width * dpr; cv.height = r.height * dpr;
    const cs = getComputedStyle(raiz), cores = [cs.getPropertyValue("--holo-base").trim() || cs.getPropertyValue("--ma").trim(), cs.getPropertyValue("--holo-acento").trim() || cs.getPropertyValue("--mb").trim()];
    const P = rows.flatMap((li) => { const b = li.getBoundingClientRect(); return Array.from({ length: 12 }, () => ({ x: b.left - r.left + 20 + Math.random() * (b.width - 40), y: b.top - r.top + b.height / 2, s: 1.2 + Math.random() * 1.8, h: 40 + Math.random() * 40, f: Math.random() * 6, d: Math.random() * 0.25, c: cores[(Math.random() * 2) | 0] })); });
    const t0 = performance.now(), T = 1300;
    const q = (now) => {
      const k = (now - t0) / T; g.setTransform(dpr, 0, 0, dpr, 0, 0); g.clearRect(0, 0, r.width, r.height);
      for (const p of P) {
        const u = Math.max(0, Math.min(1, (k - p.d) / 0.75)); if (!u) continue;
        g.globalAlpha = Math.sin(u * Math.PI) * 0.8; g.fillStyle = p.c; g.beginPath();
        g.arc(p.x + Math.sin(p.f + u * 5) * 4, p.y - p.h * (1 - Math.pow(1 - u, 2)), p.s, 0, 7); g.fill();
      }
      if (k < 1) requestAnimationFrame(q); else g.clearRect(0, 0, r.width, r.height);
    };
    requestAnimationFrame(q);
  }
  const recolhe = (li, sai) => {
    if (reduz) { li.hidden = sai; return Promise.resolve(); }
    li.hidden = false; const h = li.offsetHeight, zero = { height: "0px", opacity: 0, paddingTop: 0, paddingBottom: 0, marginTop: "-8px" };
    return li.animate(sai ? [{ height: h + "px", opacity: 1 }, zero] : [zero, { height: h + "px", opacity: 1 }], { duration: 520, easing: "cubic-bezier(.2,.8,.2,1)" }).finished.then(() => { li.hidden = sai; });
  };
  async function liberar() {
    const novos = caixas.map((c, i) => (c.checked && !foi.includes(i) ? i : -1)).filter((i) => i >= 0); if (!novos.length) return;
    ocupado = true; pinta(); bolhas(novos.map((i) => itens[i])); await pausa(120);
    foi = [...foi, ...novos]; pinta();
    await Promise.all(novos.map((i) => recolhe(itens[i], true)));
    if (lix.hidden) { lix.hidden = false; if (!reduz) lix.animate([{ opacity: 0, transform: "translateY(4px)" }, { opacity: 1, transform: "none" }], { duration: 400, easing: "ease-out" }); }
    ocupado = false; pinta(); aviso.textContent = t(`${gb(liberado())} GB liberados. Desfazer disponível.`, `${gb(liberado())} GB freed. Undo available.`);
  }
  async function desfazer() {
    const volta = foi; foi = []; lix.hidden = true; pinta();
    await Promise.all(volta.map((i) => recolhe(itens[i], false))); aviso.textContent = t("Itens de volta.", "Items back.");
  }
  bLib.addEventListener("click", liberar); bDes.addEventListener("click", desfazer);
  card.addEventListener("pointerdown", () => anim++, { capture: true }); // tocar cancela a demonstração
  pinta(false);
  const trava = () => { card.style.minHeight = ""; card.style.minHeight = card.offsetHeight + "px"; }; // liberar não faz a página pular
  document.fonts?.ready.then(trava); addEventListener("resize", trava);
  // a demonstração só começa quando o topo do cartão passa de ~75% da altura da tela, e só na primeira vez; reduced-motion: estado final direto
  if (reduz) liberar();
  else new IntersectionObserver(async (es, o) => {
    if (!es.some((e) => e.isIntersecting)) return; o.disconnect();
    const id = ++anim; await pausa(500); if (id === anim && !foi.length) liberar();
  }, { rootMargin: "0px 0px -25% 0px", threshold: 0 }).observe(card);
}

/* idioma inicial (depois de tudo declarado) */
aplicaLang(localStorage.getItem("airy-lang") || (/^pt/i.test(navigator.language) ? "pt" : "en"));

/* ---------- celular (#147): abas dentro da janela, sistemas, script ---------- */
(() => {
  const mq = matchMedia("(max-width:640px)"), tabs = $("[data-tabs=mock]"), jan = tabs?.nextElementSibling, barra = jan && $(".jbar", jan);
  const poe = () => { if (!tabs || !barra) return; if (mq.matches) barra.after(tabs); else jan.before(tabs); dispatchEvent(new Event("resize")); };
  poe(); mq.addEventListener("change", poe);
  const so = $("[data-so-m]");
  if (so) $$("[data-v]", $(".segm", so)).forEach((b) => b.addEventListener("click", () => { so.dataset.v = b.dataset.v; $$("[data-v]", b.parentElement).forEach((x) => x.setAttribute("aria-pressed", x === b)); }));
  const ver = $("[data-ver]");
  ver?.addEventListener("click", () => { const w = ver.closest(".code-w"), ab = w.classList.toggle("aberto"); ver.setAttribute("aria-expanded", ab); });
})();
