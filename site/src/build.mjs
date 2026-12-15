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
const chips = ["hard-drive", "package", "folder-git-2", "history", "layers", "zap", "cpu", "file-text"];
const marcas = [...html.matchAll(/\{\{([^}]+)\}\}/g)].map((m) => m[1]);
for (const raw of new Set(marcas)) {
  let out;
  if (raw === "chips") out = (await Promise.all(chips.map(async (c) => `<span class="chip">${svg(await dados(c), 16)}</span>`))).join("");
  else if (raw.startsWith("disc:")) out = `<span class="disc">${svg(await dados(raw.slice(5)), 20)}</span>`;
  else { const [n, s] = raw.split("|"); out = svg(await dados(n), Number(s || 20)); }
  html = html.split(`{{${raw}}}`).join(out);
}
fs.writeFileSync(path.join(aqui, "../index.html"), html);
console.log("site/index.html", html.length, "bytes");
