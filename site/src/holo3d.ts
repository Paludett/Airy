// Holo da landing: o mesmo da app (app/src/hero/cena.ts), carregado sob demanda por site/app.js.
// Build: npx esbuild site/src/holo3d.ts --bundle --minify --format=esm --outfile=site/assets/holo3d.js (de dentro de app/)
import { criarCena, type Cena } from "../../app/src/hero/cena";

export function montar(el: HTMLElement, parado: boolean, onPerdeu: () => void) {
  const cena: Cena = criarCena(el, onPerdeu, { montar: true, parado });
  let raf = 0, vivo = true;
  const loop = (ms: number) => { if (!vivo) return; cena.quadro(ms / 1000); raf = requestAnimationFrame(loop); };
  if (parado) { cena.progresso(1); cena.quadro(0.1); } else raf = requestAnimationFrame(loop);
  return {
    progresso: (v: number) => { cena.progresso(v); if (parado) cena.quadro(0.1); },
    tema: () => { cena.tema(); if (parado) cena.quadro(0.1); },
    pausa: (p: boolean) => { if (parado) return; if (p) { vivo = false; cancelAnimationFrame(raf); } else if (!vivo) { vivo = true; raf = requestAnimationFrame(loop); } },
    dispose: () => { vivo = false; cancelAnimationFrame(raf); cena.dispose(); },
  };
}
