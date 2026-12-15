# Site do Airy

Página estática (sem build em CI). Publicada pelo `.github/workflows/pages.yml` a partir de `site/`.

- `index.html` é **gerado**: edite `src/index.tpl.html` e rode `node site/src/build.mjs` (embute os ícones Lucide inline; precisa de `app/node_modules`).
- `assets/holo3d.js` é o holo do app (`app/src/hero/cena.ts`) empacotado; regenere de dentro de `app/` com
  `./node_modules/.bin/esbuild ../site/src/holo3d.ts --bundle --minify --format=esm --outfile=../site/assets/holo3d.js`.
  Carregado só quando o hero fica visível e há WebGL; senão fica o poster em canvas 2D.
- `ds/index.html`: documentação do design system do site (tokens, componentes, sections).
- Local: `python3 -m http.server $WEB_PORT --directory site`.
- Sem analytics, sem CDN, sem fontes externas. Única requisição externa: `api.github.com` (última release, para os links de download; sem release → "Em breve").
