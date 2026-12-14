import { useEffect, useRef, useState } from "react";
import type { Cena } from "./cena";
import "./computador.css";

// Quadro estático (SVG simples): sem WebGL ou falha ao carregar o chunk 3D.
function Quadro() {
  return (
    <svg viewBox="0 0 400 300" className="hero-quadro" focusable="false">
      <rect x="108" y="80" width="184" height="124" rx="16" className="hero-corpo" />
      <rect x="120" y="92" width="160" height="100" rx="8" className="hero-tela" />
      <rect x="140" y="122" width="96" height="8" rx="4" className="hero-b1" />
      <rect x="140" y="140" width="70" height="8" rx="4" className="hero-b2" />
      <rect x="140" y="158" width="110" height="8" rx="4" className="hero-b3" />
      <rect x="186" y="204" width="28" height="22" rx="3" className="hero-pe" />
      <rect x="154" y="230" width="92" height="10" rx="5" className="hero-corpo" />
    </svg>
  );
}

export default function Computador({ variante = 0 }: { variante?: number }) {
  const raiz = useRef<HTMLDivElement>(null);
  const [reduzido, setReduzido] = useState(() => matchMedia("(prefers-reduced-motion: reduce)").matches);
  const [falhou, setFalhou] = useState(false);

  useEffect(() => {
    const mq = matchMedia("(prefers-reduced-motion: reduce)");
    const f = () => setReduzido(mq.matches);
    mq.addEventListener("change", f);
    return () => mq.removeEventListener("change", f);
  }, []);

  useEffect(() => {
    const el = raiz.current;
    if (!el) return;
    let cena: Cena | undefined;
    let raf = 0;
    let cancelado = false;
    let visivel = !document.hidden;
    let naTela = true;
    const t0 = performance.now();
    const parar = () => { cancelAnimationFrame(raf); raf = 0; };
    const laco = () => {
      cena?.quadro((performance.now() - t0) / 1000);
      raf = requestAnimationFrame(laco);
    };
    const atualiza = () => {
      if (!cena || reduzido) return;
      if (visivel && naTela) { if (!raf) raf = requestAnimationFrame(laco); } else parar();
    };
    const io = new IntersectionObserver(([e]) => { naTela = e.isIntersecting; atualiza(); });
    const vis = () => { visivel = !document.hidden; atualiza(); };
    io.observe(el);
    document.addEventListener("visibilitychange", vis);
    // troca de tema: atributo data-tema ou preferência do sistema
    const mo = new MutationObserver(() => { cena?.tema(); if (reduzido) cena?.quadro(2); });
    mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-tema"] });
    const mq = matchMedia("(prefers-color-scheme: dark)");
    const aoTema = () => { cena?.tema(); if (reduzido) cena?.quadro(2); };
    mq.addEventListener("change", aoTema);
    // three só no chunk lazy
    import("./cena")
      .then(({ criarCena }) => {
        if (cancelado) return;
        cena = criarCena(el, () => { parar(); setFalhou(true); }, variante);
        if (reduzido) cena.quadro(2); // 1 quadro estático, sem rAF
        else atualiza();
      })
      .catch(() => !cancelado && setFalhou(true));
    return () => {
      cancelado = true;
      parar();
      io.disconnect();
      mo.disconnect();
      mq.removeEventListener("change", aoTema);
      document.removeEventListener("visibilitychange", vis);
      cena?.dispose();
    };
  }, [reduzido, variante]);

  return (
    <div className="hero" aria-hidden="true">
      {falhou ? <Quadro /> : <div ref={raiz} className="hero-cena" />}
    </div>
  );
}
