// Gera site/index.html a partir de index.tpl.html, embutindo ícones Lucide (SVG inline, sem CDN).
// Uso: node site/src/build.mjs  (precisa de app/node_modules)
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
const aqui = path.dirname(fileURLToPath(import.meta.url));
const IC = path.join(aqui, "../../app/node_modules/lucide-react/dist/esm/icons/");
const alias = { trash: "trash", "trash-2": "trash" };
const cache = {};
async function dados(n) {
  if (cache[n]) return cache[n];
  const m = await import(IC + (alias[n] || n) + ".mjs");
  return (cache[n] = m.__iconData?.node ?? (await import(IC + fs.readFileSync(IC + n + ".mjs", "utf8").match(/\.\/([\w-]+)\.mjs/)[1] + ".mjs")).__iconData.node);
}
const svg = (node, s) => `<svg class="ic" width="${s}" height="${s}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${node.map(([t, a]) => `<${t} ${Object.entries(a).filter(([k]) => k !== "key").map(([k, v]) => `${k}="${v}"`).join(" ")}/>`).join("")}</svg>`;
let html = fs.readFileSync(path.join(aqui, "index.tpl.html"), "utf8");
const chips = [];
const osd = (n) => fs.readFileSync(path.join(aqui, "icons", n + ".txt"), "utf8").trim();
const sprite = `<svg class="sprite" aria-hidden="true" focusable="false">${["windows", "linux", "apple", "tauri", "rust", "github", "osi"].map((n) => `<symbol id="os-${n}" viewBox="0 0 24 24"><path fill="currentColor" d="${osd(n)}"/></symbol>`).join("")}<symbol id="os-terminal" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m4 17 6-6-6-6"/><path d="M12 19h8"/></g></symbol><symbol id="os-download" viewBox="0 0 24 24"><g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5"/><path d="M12 15V3"/></g></symbol></svg>`;
const marcas = [...html.matchAll(/\{\{([^}]+)\}\}/g)].map((m) => m[1]);
for (const raw of new Set(marcas)) {
  let out;
  if (raw === "chips") out = (await Promise.all(chips.map(async (c) => `<span class="chip">${svg(await dados(c), 16)}</span>`))).join("");
  else if (raw === "sprite") out = sprite;
  else if (raw.startsWith("os:")) { const [n, sz] = raw.slice(3).split("|"); out = `<svg class="ic os" width="${sz || 20}" height="${sz || 20}" aria-hidden="true"><use href="#os-${n}"/></svg>`; }
  else if (raw.startsWith("disc:")) out = `<span class="disc">${svg(await dados(raw.slice(5)), 20)}</span>`;
  else { const [n, s] = raw.split("|"); out = svg(await dados(n), Number(s || 20)); }
  html = html.split(`{{${raw}}}`).join(out);
}
// cache busting: ?v=<hash curto do conteúdo> em CSS/JS (o GitHub Pages guarda cache por ~10 min)
const crypto = await import("node:crypto");
const lê = (f) => { try { return fs.readFileSync(path.join(aqui, "..", f)); } catch { return ""; } };
const v = crypto.createHash("sha1").update(["style.css", "app.js", "theme.js", "assets/holo3d.js"].map(lê).join("\n")).digest("hex").slice(0, 8);
html = html.replace('<html lang="pt-BR">', `<html lang="pt-BR" data-v="${v}">`).replace('src="theme.js"', `src="theme.js?v=${v}"`).replace('href="style.css"', `href="style.css?v=${v}"`).replace('src="app.js"', `src="app.js?v=${v}"`);
fs.writeFileSync(path.join(aqui, "../index.html"), html);
console.log("site/index.html", html.length, "bytes");
