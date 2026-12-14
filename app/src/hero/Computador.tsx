import { useEffect, useRef, useState } from "react";
import "./computador.css";

// Quadro estático (SVG simples): reduced-motion e falha ao carregar o player.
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

export default function Computador() {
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
    if (reduzido || !el) return;
    let anim: { destroy(): void; play(): void; pause(): void } | undefined;
    let cancelado = false;
    let visivel = !document.hidden;
    let naTela = true;
    const atualiza = () => (visivel && naTela ? anim?.play() : anim?.pause());
    const io = new IntersectionObserver(([e]) => {
      naTela = e.isIntersecting;
      atualiza();
    });
    const vis = () => {
      visivel = !document.hidden;
      atualiza();
    };
    io.observe(el);
    document.addEventListener("visibilitychange", vis);
    // lottie_light: sem expressões do After Effects, logo sem eval (CSP)
    Promise.all([import("lottie-web/build/player/lottie_light"), import("./computador.json")])
      .then(([{ default: lottie }, { default: dados }]) => {
        if (cancelado) return;
        anim = lottie.loadAnimation({ container: el, renderer: "svg", loop: true, autoplay: false, animationData: dados });
        atualiza();
      })
      .catch(() => !cancelado && setFalhou(true));
    return () => {
      cancelado = true;
      io.disconnect();
      document.removeEventListener("visibilitychange", vis);
      anim?.destroy();
    };
  }, [reduzido]);

  return (
    <div className="hero" aria-hidden="true">
      {reduzido || falhou ? <Quadro /> : <div ref={raiz} className="hero-lottie" />}
    </div>
  );
}
