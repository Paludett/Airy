# Site do Airy

Página estática. Publicada pelo `.github/workflows/pages.yml`, que gera `index.html` e `assets/holo3d.js` no CI (`npm ci` em `app/` + esbuild + `build.mjs`) antes de publicar `site/`. Os dois arquivos gerados estão no `.gitignore`.

- `index.html` é **gerado** (não commitado): edite `src/index.tpl.html` e rode `node site/src/build.mjs` (embute os ícones Lucide inline; precisa de `app/node_modules`).
- `assets/holo3d.js` é o holo (gerado, não commitado) do app (`app/src/hero/cena.ts`) empacotado; para servir local, gere de dentro de `app/` com
  `./node_modules/.bin/esbuild ../site/src/holo3d.ts --bundle --minify --format=esm --outfile=../site/assets/holo3d.js`.
  Carregado só quando o hero fica visível e há WebGL; senão fica o poster em canvas 2D.
- **Assets opcionais (o Lorenzo cria):** a página funciona sem eles, o espaço some ou cai no fallback. Coloque em `site/assets/`:
  - `lixeira.webm` + `lixeira.mp4` (+ `lixeira.jpg` de poster, opcional): vídeo de um item indo para a Lixeira do SO, **1280×800, 6–10 s, mudo, ≤ 1,5 MB** cada. Entra no card "Lixeira primeiro" no lugar do mini-mock (ative com `"lixeira": true` em `assets/extras.json`). Autoplay só quando visível; com reduced-motion fica com controles.
  - `ilustracao-lixeira.webp` (ou `.svg`): **1600×600, fundo transparente**, partículas de um arquivo pousando numa lixeira aberta. Entra ao lado de "Zero arquivos apagados…" (faixa `.fato`); ative com `"ilustracao": "webp"` (ou `"svg"`) em `assets/extras.json`.
- `assets/og.png` (1200×630) vem de `src/og.html` (screenshot headless: `google-chrome --headless=new --window-size=1200,630 --screenshot=site/assets/og.png file://$PWD/site/src/og.html`).
- Dados do mock e dos scripts são de exemplo (genéricos); nunca do disco real.
- Logos dos sistemas: `src/icons/` (Linux e Apple do Simple Icons, CC0; Windows desenhado à mão, ver `LEIA-ME.md`), embutidas como sprite SVG pelo `build.mjs`.
- Cor do holo no tema claro: variáveis `--holo-base`/`--holo-acento` em `style.css` (padrão: gradiente rosa→roxo). Prévia: `?holo=a` (azul), `?holo=b` (roxo), `?holo=c` (gradiente).
- `ds/index.html`: documentação do design system do site (tokens, componentes, sections).
- `ds/` reaproveita `site/assets/` (fontes, marca, capturas).
- Local (rode os dois comandos acima antes): `python3 -m http.server $WEB_PORT --directory site`.
- Sem analytics, sem CDN, sem fontes externas. Única requisição externa: `api.github.com` (última release, para os links de download; sem release → "Em breve").

- Cache: o `build.mjs` grava `?v=<hash>` (conteúdo de style.css, app.js, theme.js e holo3d.js) nos links do `index.html` e em `data-v` (usado no import do holo), para o GitHub Pages não servir arquivos velhos.
