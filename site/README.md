# Site do Airy

Página estática. Publicada pelo `.github/workflows/pages.yml`, que gera `index.html` e `assets/holo3d.js` no CI (`npm ci` em `app/` + esbuild + `build.mjs`) antes de publicar `site/`. Os dois arquivos gerados estão no `.gitignore`.

- `index.html` é **gerado** (não commitado): edite `src/index.tpl.html` e rode `node site/src/build.mjs` (embute os ícones Lucide inline; precisa de `app/node_modules`).
- `assets/holo3d.js` é o holo (gerado, não commitado) do app (`app/src/hero/cena.ts`) empacotado; para servir local, gere de dentro de `app/` com
  `./node_modules/.bin/esbuild ../site/src/holo3d.ts --bundle --minify --format=esm --outfile=../site/assets/holo3d.js`.
  Carregado só quando o hero fica visível e há WebGL; senão fica o poster em canvas 2D.
- `ds/index.html`: documentação do design system do site (tokens, componentes, sections).
- `ds/` reaproveita `site/assets/` (fontes, marca, capturas).
- Local (rode os dois comandos acima antes): `python3 -m http.server $WEB_PORT --directory site`.
- Sem analytics, sem CDN, sem fontes externas. Única requisição externa: `api.github.com` (última release, para os links de download; sem release → "Em breve").
