import {
  AdditiveBlending, BufferAttribute, BufferGeometry, Color, NormalBlending,
  PerspectiveCamera, Points, Scene, ShaderMaterial, WebGLRenderer,
} from "three";

// Computador procedural (monitor + gabinete + teclado): [largura, altura, prof., x, y, z]
const CAIXAS: number[][] = [
  [1.7, 1.05, 0.08, -0.4, 0.6, 0],
  [0.14, 0.3, 0.1, -0.4, -0.07, 0],
  [0.7, 0.04, 0.4, -0.4, -0.24, 0.05],
  [0.55, 1.3, 0.85, 1.3, 0.0, 0.1],
  [1.4, 0.05, 0.5, -0.4, -0.5, 0.95],
];
const PONTOS = 14000;
const TAM = 6;
const Y_MIN = -0.55, Y_ALT = 2.0;
const T_MONTA = 1.7, T_DESFAZ = 0.65; // segundos
const R_NUVEM = 1.5; // raio da nuvem de partículas espalhadas
const LIM_X = 0.6; // limite da inclinação (eixo X) ao arrastar

const rnd = (a: number) => (Math.random() - 0.5) * a;
const suave = (x: number) => x * x * (3 - 2 * x);

// pontos nas faces (peso pela área) e nas arestas de cada caixa
function amostrar(): { pos: Float32Array; seed: Float32Array; origem: Float32Array } {
  const pos = new Float32Array(PONTOS * 3);
  const seed = new Float32Array(PONTOS);
  const area = CAIXAS.map(([w, h, d]) => 2 * (w * h + w * d + h * d));
  const soma = area.reduce((a, b) => a + b, 0);
  for (let i = 0; i < PONTOS; i++) {
    let r = Math.random() * soma, k = 0;
    while (k < CAIXAS.length - 1 && r > area[k]) r -= area[k++];
    const [w, h, d, x, y, z] = CAIXAS[k];
    const e = [w, h, d], p = [rnd(w), rnd(h), rnd(d)];
    if (Math.random() < 0.4) {
      const livre = Math.floor(Math.random() * 3);
      for (let a = 0; a < 3; a++) if (a !== livre) p[a] = Math.sign(Math.random() - 0.5) * e[a] / 2;
    } else {
      const fa = [h * d, w * d, w * h];
      let q = Math.random() * (fa[0] + fa[1] + fa[2]), a = 0;
      while (a < 2 && q > fa[a]) q -= fa[a++];
      p[a] = Math.sign(Math.random() - 0.5) * e[a] / 2;
    }
    pos.set([p[0] + x, p[1] + y, p[2] + z], i * 3);
    seed[i] = Math.random();
  }
  // posição espalhada de onde as partículas partem (montagem) e para onde vão (dissolução)
  // nuvem esférica (cabe no quadro), não um retângulo
  const origem = new Float32Array(PONTOS * 3);
  for (let i = 0; i < PONTOS; i++) {
    const u = Math.random() * 2 - 1, a = Math.random() * Math.PI * 2, r = R_NUVEM * Math.cbrt(Math.random());
    const q = Math.sqrt(1 - u * u);
    origem.set([r * q * Math.cos(a), 0.35 + r * u, r * q * Math.sin(a)], i * 3);
  }
  return { pos, seed, origem };
}

const VERT = `
uniform float uTempo; uniform float uTam; uniform float uPixel; uniform float uScan; uniform float uProg;
attribute float aSeed; attribute vec3 aOrigem; varying float vBrilho; varying float vBorda;
void main() {
  vec3 p = mix(aOrigem, position, uProg);
  p += 0.012 * vec3(sin(uTempo * 2.0 + aSeed * 40.0), cos(uTempo * 1.7 + aSeed * 23.0), sin(uTempo * 1.3 + aSeed * 11.0));
  float h = (position.y - ${Y_MIN.toFixed(2)}) / ${Y_ALT.toFixed(2)};
  vBrilho = smoothstep(0.3, 0.0, abs(h - uScan)) * 0.6;
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_PointSize = uTam * uPixel * (1.0 + 1.2 * vBrilho) / -mv.z;
  gl_Position = projectionMatrix * mv;
  vec2 n = gl_Position.xy / gl_Position.w;
  vBorda = 1.0 - smoothstep(0.8, 1.0, length(n)); // alfa ~0 perto das bordas do quadro
}`;
const FRAG = `
uniform vec3 uBase; uniform vec3 uAcento; uniform float uAlfa; varying float vBrilho; varying float vBorda;
void main() {
  float d = length(gl_PointCoord - 0.5);
  if (d > 0.5) discard;
  vec3 c = mix(uBase, uAcento, clamp(0.35 + vBrilho, 0.0, 1.0));
  gl_FragColor = vec4(c, uAlfa * vBorda * (0.55 + 0.45 * vBrilho) * smoothstep(0.5, 0.3, d));
}`;

export type Cena = {
  quadro(t: number): void;
  tema(): void;
  desfazer(aoFim: () => void): void; // espalha e some em ~1 s, depois chama aoFim
  progresso(v: number | null): void; // fixa a montagem (0 = nuvem, 1 = computador); null volta ao automático. Usado pela landing
  dispose(): void;
};
export type Opcoes = { montar: boolean; parado: boolean }; // parado = reduced-motion: sem rAF nem inércia

// lança erro se não houver WebGL; onPerdeu avisa se o contexto cair depois
export function criarCena(el: HTMLElement, onPerdeu: () => void, op: Opcoes): Cena {
  const pixel = Math.min(window.devicePixelRatio || 1, 2);
  const renderer = new WebGLRenderer({ antialias: false, alpha: true });
  renderer.setPixelRatio(pixel);
  renderer.setClearColor(0x000000, 0);
  const canvas = renderer.domElement;
  canvas.className = "hero-canvas";
  canvas.addEventListener("webglcontextlost", onPerdeu);
  el.appendChild(canvas);

  const cena = new Scene();
  const cam = new PerspectiveCamera(32, 4 / 3, 0.1, 50);
  cam.position.set(0, 0.5, 6.6);
  cam.lookAt(0, 0.35, 0);

  const { pos, seed, origem } = amostrar();
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(pos, 3));
  geo.setAttribute("aOrigem", new BufferAttribute(origem, 3));
  geo.setAttribute("aSeed", new BufferAttribute(seed, 1));
  const mat = new ShaderMaterial({
    vertexShader: VERT, fragmentShader: FRAG, transparent: true, depthWrite: false,
    uniforms: {
      uTempo: { value: 0 }, uScan: { value: 0 }, uTam: { value: TAM }, uPixel: { value: pixel },
      uProg: { value: op.montar ? 0 : 1 },
      uBase: { value: new Color() }, uAcento: { value: new Color() }, uAlfa: { value: 1 },
    },
  });
  const pontos = new Points(geo, mat);
  cena.add(pontos);

  let alfaBase = 1;
  function tema() {
    const css = getComputedStyle(document.documentElement);
    const cor = (v: string, alt?: string) => new Color(css.getPropertyValue(v).trim() || (alt && css.getPropertyValue(alt).trim()) || "#888");
    const fundo = cor("--fundo");
    const escuro = fundo.r * 0.3 + fundo.g * 0.59 + fundo.b * 0.11 < 0.5;
    mat.uniforms.uBase.value.copy(cor("--holo-base", "--texto")); // --holo-* só existem na landing
    mat.uniforms.uAcento.value.copy(cor("--holo-acento", "--acento"));
    mat.blending = escuro ? AdditiveBlending : NormalBlending;
    alfaBase = escuro ? 0.9 : 1;
    mat.needsUpdate = true;
  }
  tema();

  function tamanho() {
    const w = el.clientWidth || 320, h = el.clientHeight || 240;
    renderer.setSize(w, h, false);
    cam.aspect = w / h;
    cam.updateProjectionMatrix();
    mat.uniforms.uTam.value = TAM * (h / 240);
  }
  tamanho();
  const ro = new ResizeObserver(tamanho);
  ro.observe(el);

  // fases: montando → pronto → desfazendo → fora
  let fase: "montando" | "pronto" | "desfazendo" | "fora" = op.montar ? "montando" : "pronto";
  let tFase = -1, tAnt = -1, aoFim: (() => void) | undefined;
  let fixo: number | null = null;
  let giro = 0; // balanço lento automático
  let offX = 0, offY = 0, vX = 0, vY = 0, arrasta = false, lx = 0, ly = 0, lt = 0;

  function desenhar() {
    pontos.rotation.y = giro + offY;
    pontos.rotation.x = offX;
    renderer.render(cena, cam);
  }

  // arrastar gira (X limitado), com inércia; ao soltar volta devagar à rotação lenta
  const noDown = (e: PointerEvent) => {
    arrasta = true; vX = vY = 0; lx = e.clientX; ly = e.clientY; lt = e.timeStamp;
    canvas.setPointerCapture(e.pointerId);
    canvas.classList.add("hero-arrasta");
  };
  const noMove = (e: PointerEvent) => {
    if (!arrasta) return;
    const dt = Math.max((e.timeStamp - lt) / 1000, 0.008);
    const dy = (e.clientX - lx) * 0.01, dx = (e.clientY - ly) * 0.01;
    offY += dy;
    offX = Math.max(-LIM_X, Math.min(LIM_X, offX + dx));
    vY = Math.max(-8, Math.min(8, 0.7 * vY + 0.3 * (dy / dt)));
    vX = Math.max(-8, Math.min(8, 0.7 * vX + 0.3 * (dx / dt)));
    lx = e.clientX; ly = e.clientY; lt = e.timeStamp;
    if (op.parado) desenhar(); // sem rAF: redesenha direto
  };
  const noUp = () => {
    arrasta = false;
    canvas.classList.remove("hero-arrasta");
    if (op.parado) vX = vY = 0; // sem inércia
  };
  canvas.addEventListener("pointerdown", noDown);
  canvas.addEventListener("pointermove", noMove);
  canvas.addEventListener("pointerup", noUp);
  canvas.addEventListener("pointercancel", noUp);

  return {
    tema,
    progresso(v) { fixo = v; },
    desfazer(f) {
      if (fase === "desfazendo" || fase === "fora") return;
      fase = "desfazendo"; tFase = -1; aoFim = f;
    },
    quadro(t) {
      const dt = tAnt < 0 ? 0 : Math.min(t - tAnt, 0.1);
      tAnt = t;
      if (tFase < 0) tFase = t;
      const d = t - tFase;
      let prog = 1, fade = 1;
      if (fase === "montando") { prog = suave(Math.min(d / T_MONTA, 1)); if (d >= T_MONTA) fase = "pronto"; }
      else if (fase === "desfazendo") {
        const x = Math.min(d / T_DESFAZ, 1);
        prog = 1 - suave(x); fade = 1 - x;
        if (x >= 1) { fase = "fora"; aoFim?.(); aoFim = undefined; }
      } else if (fase === "fora") { prog = 0; fade = 0; }
      mat.uniforms.uProg.value = fixo ?? prog;
      mat.uniforms.uAlfa.value = alfaBase * fade;
      mat.uniforms.uTempo.value = t;
      mat.uniforms.uScan.value = (t * 0.25) % 1.4 - 0.2;
      giro = Math.sin(t * 0.25) * 0.6 - 0.3;
      if (!arrasta && !op.parado) {
        offY += vY * dt; offX = Math.max(-LIM_X, Math.min(LIM_X, offX + vX * dt));
        const k = Math.exp(-3 * dt), volta = Math.exp(-0.6 * dt);
        vX *= k; vY *= k; offX *= volta;
        offY = ((offY + Math.PI) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI) - Math.PI; // evita desenrolar voltas
        offY *= volta;
      }
      desenhar();
    },
    dispose() {
      ro.disconnect();
      canvas.removeEventListener("webglcontextlost", onPerdeu);
      canvas.removeEventListener("pointerdown", noDown);
      canvas.removeEventListener("pointermove", noMove);
      canvas.removeEventListener("pointerup", noUp);
      canvas.removeEventListener("pointercancel", noUp);
      geo.dispose();
      mat.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
      canvas.remove();
    },
  };
}
