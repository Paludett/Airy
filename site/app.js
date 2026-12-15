// Landing do Airy: idioma, tema, download por SO, holo (three.js sob demanda). Sem rastreio, sem CDN.
const $ = (s, r = document) => r.querySelector(s), $$ = (s, r = document) => [...r.querySelectorAll(s)];
const raiz = document.documentElement, reduz = matchMedia("(prefers-reduced-motion:reduce)").matches;

/* ---------- idioma ---------- */
const EN = {
  pular: "Skip to content", "nav.recursos": "Features", "nav.seg": "Security", "nav.so": "Systems", "nav.dl": "Download", baixar: "Download", baixar2: "Download Airy",
  tema: "Toggle theme", holo: "Particle hologram of a computer",
  "hero.eyebrow": "Cleaning with consent", "hero.h1a": "Space back.", "hero.h1b": "No scare.", "hero.lede": "Nothing is deleted without your confirmation. Windows, Linux and macOS.", "hero.cta": "Download Airy", "hero.gb": "GB freed (example)",
  "cmp.eyebrow": "Why trust it", "cmp.h": "Typical cleaner",
  "cmp.n1": "Deletes right away, shows nothing", "cmp.s1": "Dry run and confirmation", "cmp.n2": "Sends your data to the cloud", "cmp.s2": "100% local, no telemetry",
  "cmp.n3": "Touches drivers and runtimes", "cmp.s3": "Protected items never show up", "cmp.n4": "Permanent deletion", "cmp.s4": "Recycle bin by default",
  "rec.eyebrow": "Features", "rec.h": "Built so you can trust it",
  "c1.t": "Live scan", "c1.d": "The GB counter climbs while Airy looks for caches, old downloads and huge files.",
  "c2.t": "Risk per item", "c2.d": "Every suggestion has a badge: safe, review or careful.",
  "c3.t": "Dry run first", "c3.d": "Shows what would go and how much it frees before touching any file.",
  "c4.t": "Recycle bin by default", "c4.d": "Permanent deletion only for what regenerates, with an extra confirmation.",
  "c5.t": "Protected items", "c5.d": "Drivers, runtimes and Steam never become suggestions.",
  "c6.t": "Dev projects", "c6.d": "Old <code>node_modules</code> and <code>target/</code>, with the last-used date.",
  "c7.t": "History", "c7.d": "Every cleanup is logged so you can check it later.",
  "c8.t": "100% local", "c8.d": "No telemetry, no account, no cloud.",
  shot1: "Scan", shot2: "Results with risk per item", shot3: "Confirmation before deleting", "shot.nota": "Screenshots with sample data.",
  "so.eyebrow": "One core, three systems", "so.h": "Rules for each system",
  "so.w1": "Registry, AppX and DISM", "so.w2": "Generates a .ps1 you review", "so.w3": "Elevation only for the action that needs it",
  "so.l1": "apt, Flatpak, snap and caches", "so.l2": "Generates a .sh you review", "so.l3": "Admin password per action",
  "so.m1": "Homebrew, Xcode and caches", "so.m2": "Generates a .sh you review", "so.m3": "Asks for the password only when needed",
  "dl.eyebrow": "Download", "dl.h": "Download for your system", "dl.w": "Windows 10 or later", "dl.l": "x64 and arm64", "dl.m": "First time: right-click → Open (Gatekeeper)", "dl.todas": "All versions",
  "fim.h": "Free up space today.", "ft.d": "Open source, no telemetry.", "ft.proj": "Project", "ft.legal": "Legal", "ft.lic": "MIT license", "ft.ds": "Design system",
  "dl.soon": "Coming soon", "dl.get": "Download",
};
$$("[data-i18n]").forEach((e) => (e.dataset.pt = e.innerHTML));
$$("[data-i18n-aria]").forEach((e) => (e.dataset.ptAria = e.getAttribute("aria-label")));
let lang = "pt";
function aplicaLang(l) {
  lang = l;
  raiz.lang = l === "en" ? "en" : "pt-BR";
  $$("[data-i18n]").forEach((e) => { const k = e.dataset.i18n; e.innerHTML = l === "en" && EN[k] ? EN[k] : e.dataset.pt; });
  $$("[data-i18n-aria]").forEach((e) => { const k = e.dataset.i18nAria; e.setAttribute("aria-label", l === "en" && EN[k] ? EN[k] : e.dataset.ptAria); });
  $("[data-lang-rotulo]").textContent = l === "en" ? "PT" : "EN";
  document.title = l === "en" ? "Airy · Space back, no scare" : "Airy · Espaço de volta, sem susto";
  if (baixados) pintaLinks();
  textoCta();
}
const salvo = localStorage.getItem("airy-lang");
$("[data-lang]").addEventListener("click", () => { const l = lang === "en" ? "pt" : "en"; localStorage.setItem("airy-lang", l); aplicaLang(l); });

/* ---------- tema: imagem da varredura segue o tema ---------- */
const trocaImg = () => $$("[data-tema-img]").forEach((i) => (i.src = `assets/${i.dataset.temaImg}-${raiz.dataset.tema === "escuro" ? "escuro" : "claro"}.webp`));
raiz.addEventListener("tema", trocaImg); trocaImg();
$$(".card,.cmp-l").forEach((e) => e.classList.add("reveal"));
const io = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && e.target.classList.add("on")), { threshold: 0.1 });
$$(".reveal").forEach((e) => io.observe(e));

/* ---------- download por SO ---------- */
const ua = (navigator.userAgentData?.platform || navigator.platform || "") + " " + navigator.userAgent;
const meuSO = /win/i.test(ua) ? "windows" : /mac|iphone|ipad/i.test(ua) ? "macos" : /linux|x11|cros/i.test(ua) && !/android/i.test(ua) ? "linux" : null;
const NOMES = { windows: "Windows", linux: "Linux", macos: "macOS" };
const EXT = { windows: [[/\.exe$/i, ".exe"], [/\.msi$/i, ".msi"]], linux: [[/\.AppImage$/i, "AppImage"], [/\.deb$/i, ".deb"]], macos: [[/\.dmg$/i, ".dmg"]] };
let baixados = null; // assets da última release ou [] se não houver
function textoCta() {
  const t = $("[data-cta-txt]");
  if (meuSO) t.textContent = lang === "en" ? `Download for ${NOMES[meuSO]}` : `Baixar para ${NOMES[meuSO]}`;
}
function pintaLinks() {
  $$("[data-os]").forEach((c) => {
    const box = $("[data-links]", c), os = c.dataset.os;
    box.replaceChildren();
    const achados = EXT[os].map(([re, rot]) => [baixados.find((a) => re.test(a.name)), rot]).filter(([a]) => a);
    if (!achados.length) {
      const b = document.createElement("a"); b.className = "btn"; b.setAttribute("aria-disabled", "true"); b.textContent = EN["dl.soon"] && lang === "en" ? EN["dl.soon"] : "Em breve"; box.append(b);
    } else for (const [a, rot] of achados) {
      const b = document.createElement("a"); b.className = "btn"; b.href = a.browser_download_url; b.rel = "noopener"; b.textContent = (lang === "en" ? "Download " : "Baixar ") + rot; box.append(b);
    }
  });
}
$$("[data-os]").forEach((c) => c.dataset.os === meuSO && c.classList.add("sugerido"));
textoCta();
fetch("https://api.github.com/repos/Paludett/Airy/releases/latest", { headers: { Accept: "application/vnd.github+json" } })
  .then((r) => (r.ok ? r.json() : { assets: [] })).catch(() => ({ assets: [] }))
  .then((j) => { baixados = j.assets || []; pintaLinks(); });

/* ---------- holo: poster 2D (fallback) + three.js sob demanda ---------- */
const hero = $("#hero"), canvas = $("[data-holo]"), wrap = $("[data-holo-wrap]");
let prog = reduz ? 1 : 0, holo3d = null;
function poster() {
  const x = canvas.getContext("2d"), W = canvas.width, H = canvas.height, P = [];
  const rect = (x0, y0, x1, y1, n) => { const w = x1 - x0, h = y1 - y0; for (let i = 0; i < n; i++) { const p = (w + h) * 2 * i / n; let X, Y; if (p < w) { X = x0 + p; Y = y0; } else if (p < w + h) { X = x1; Y = y0 + p - w; } else if (p < 2 * w + h) { X = x1 - (p - w - h); Y = y1; } else { X = x0; Y = y1 - (p - 2 * w - h); } P.push([X, Y]); } };
  rect(120, 70, 520, 330, 320); rect(140, 90, 500, 310, 220); rect(290, 330, 350, 400, 40); rect(220, 400, 420, 415, 80);
  const suj = P.map((_, i) => ((i * 2654435761) >>> 0) % 100 < 45);
  return () => {
    const cs = getComputedStyle(raiz), a = cs.getPropertyValue("--ma").trim(), b = cs.getPropertyValue("--mb").trim();
    x.clearRect(0, 0, W, H);
    P.forEach((p, i) => { const s = suj[i] && prog < 1; x.globalAlpha = s ? 0.5 * (1 - prog) + 0.15 : 0.85; x.fillStyle = s ? "#888" : i % 2 ? a : b; x.beginPath(); x.arc(p[0] + (s ? (i % 7 - 3) * 2 * (1 - prog) : 0), p[1] - (s ? prog * 60 : 0), s ? 2.2 : 1.7, 0, 7); x.fill(); });
  };
}
const desenha2d = poster(); desenha2d();
raiz.addEventListener("tema", () => { desenha2d(); holo3d?.tema(); });
const temWebGL = () => { try { return !!document.createElement("canvas").getContext("webgl"); } catch { return false; } };
const GB = $("[data-gb]");
function aoRolar() {
  const r = hero.getBoundingClientRect(), total = Math.max(hero.offsetHeight - innerHeight, 1);
  const p = reduz ? 1 : Math.min(1, Math.max(0, -r.top / total));
  prog = p; GB.textContent = Math.round(p * 42);
  if (holo3d) holo3d.progresso(0.2 + 0.8 * p); else desenha2d();
}
addEventListener("scroll", aoRolar, { passive: true }); aoRolar();
if (!reduz) {
  const ioh = new IntersectionObserver(async (es) => {
    const vis = es[0].isIntersecting;
    if (holo3d) return holo3d.pausa(!vis);
    if (!vis || !temWebGL()) return;
    try {
      const { montar } = await import("./assets/holo3d.js");
      holo3d = montar(wrap, false, () => { holo3d?.dispose(); holo3d = null; canvas.hidden = false; });
      canvas.hidden = true; aoRolar();
    } catch { /* mantém o poster 2D */ }
  });
  ioh.observe(hero);
}

/* idioma inicial (depois de tudo declarado) */
aplicaLang(salvo || (/^pt/i.test(navigator.language) ? "pt" : "en"));
