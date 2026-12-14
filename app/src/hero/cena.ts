import {
  AdditiveBlending, BufferAttribute, BufferGeometry, Color, NormalBlending,
  PerspectiveCamera, Points, Scene, ShaderMaterial, WebGLRenderer,
} from "three";

type Caixa = number[]; // [largura, altura, prof., x, y, z, rotX?]
export type Opcoes = {
  caixas: Caixa[]; n: number; tam: number; arestas: number; // arestas: fração dos pontos em arestas
  suave?: number; eixoScan?: 0 | 1; grade?: boolean; codigo?: boolean; aneis?: boolean; montagem?: boolean;
};

const DESKTOP: Caixa[] = [
  [1.7, 1.05, 0.08, -0.4, 0.6, 0],
  [0.14, 0.3, 0.1, -0.4, -0.07, 0],
  [0.7, 0.04, 0.4, -0.4, -0.24, 0.05],
  [0.55, 1.3, 0.85, 1.3, 0.0, 0.1],
  [1.4, 0.05, 0.5, -0.4, -0.5, 0.95],
];
const NOTE: Caixa[] = [
  [1.9, 0.06, 1.2, 0, -0.5, 0.5],
  [1.9, 1.2, 0.06, 0, 0.05, -0.2, -0.18],
];
// 0 = versão atual (produção); 1–5 = variações da galeria de desenvolvimento
export const VARIANTES: Record<number, Opcoes> = {
  0: { caixas: DESKTOP, n: 6000, tam: 11, arestas: 0.4 },
  1: { caixas: DESKTOP, n: 14000, tam: 6, arestas: 0.4, suave: 1 },
  2: { caixas: DESKTOP, n: 8000, tam: 9, arestas: 1, grade: true },
  3: { caixas: NOTE, n: 9000, tam: 8, arestas: 0.35, codigo: true },
  4: { caixas: DESKTOP, n: 7000, tam: 9, arestas: 0.4, aneis: true, eixoScan: 1 },
  5: { caixas: DESKTOP, n: 9000, tam: 8, arestas: 0.4, montagem: true },
};
const Y_MIN = -0.55, Y_ALT = 2.0, X_MIN = -2.0, X_LAR = 4.0;

function rnd(a: number) { return (Math.random() - 0.5) * a; }
const sgn = () => (Math.random() < 0.5 ? -1 : 1);

type Buf = { pos: number[]; seed: number[]; extra: number[] };
function ponto(b: Buf, x: number, y: number, z: number, extra = 0) {
  b.pos.push(x, y, z); b.seed.push(Math.random()); b.extra.push(extra);
}

// pontos nas faces (peso pela área) e arestas de cada caixa
function amostrar(o: Opcoes): Buf {
  const b: Buf = { pos: [], seed: [], extra: [] };
  const area = o.caixas.map(([w, h, d]) => 2 * (w * h + w * d + h * d));
  const soma = area.reduce((x, y) => x + y, 0);
  for (let i = 0; i < o.n; i++) {
    let r = Math.random() * soma, k = 0;
    while (k < o.caixas.length - 1 && r > area[k]) r -= area[k++];
    const [w, h, d, x, y, z, rx = 0] = o.caixas[k];
    const e = [w, h, d], p = [rnd(w), rnd(h), rnd(d)];
    if (Math.random() < o.arestas) {
      const livre = Math.floor(Math.random() * 3);
      for (let a = 0; a < 3; a++) if (a !== livre) p[a] = sgn() * e[a] / 2;
    } else {
      const fa = [h * d, w * d, w * h];
      let q = Math.random() * (fa[0] + fa[1] + fa[2]), a = 0;
      while (a < 2 && q > fa[a]) q -= fa[a++];
      p[a] = sgn() * e[a] / 2;
    }
    const c = Math.cos(rx), sn = Math.sin(rx); // rotação em X (tampa do notebook)
    ponto(b, p[0] + x, p[1] * c - p[2] * sn + y, p[1] * sn + p[2] * c + z);
  }
  if (o.grade) { // grade HUD no chão, em perspectiva
    for (let i = -6; i <= 6; i++) for (let j = 0; j < 60; j++) {
      const t = -1.8 + (j / 59) * 3.8;
      ponto(b, i * 0.4, -0.56, t); ponto(b, t * 1.1, -0.56, i * 0.3 + 0.2);
    }
  }
  if (o.codigo) { // linhas de "código" na tela: extra = nº da linha (1..)
    for (let r = 0; r < 12; r++) {
      const len = 5 + Math.floor(Math.random() * 20), ini = Math.floor(Math.random() * 6);
      for (let j = 0; j < len; j++) {
        const yy = 0.5 - r * 0.085 - 0.05, zz = -0.2 + 0.05 + (yy - 0.05) * -0.18; // acompanha a inclinação
        ponto(b, -0.8 + (ini + j) * 0.055, yy + 0.05, zz + 0.04, r + 1);
      }
    }
  }
  if (o.aneis) { // arcos pontilhados orbitando (extra < 0) + marcas de mira nos cantos
    const an = [[2.0, 1.2, 1], [2.45, 0.4, -1.5], [1.6, 0.8, 2]];
    an.forEach(([raio, tilt, vel], i) => {
      for (let j = 0; j < 360; j++) {
        const th = (j / 360) * Math.PI * 2;
        if (Math.sin(th * 3 + i) < -0.2) continue;
        const cx = Math.cos(th) * raio, cz = Math.sin(th) * raio;
        ponto(b, cx, 0.35 + cz * Math.sin(tilt), cz * Math.cos(tilt), -vel);
      }
    });
    for (const [sx, sy] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) {
      for (let j = 0; j < 14; j++) {
        ponto(b, sx * (2.3 - j * 0.03), 0.35 + sy * 1.55, 0); ponto(b, sx * 2.3, 0.35 + sy * (1.55 - j * 0.03), 0);
      }
    }
  }
  return b;
}

const VERT = `
uniform float uTempo; uniform float uTam; uniform float uPixel; uniform float uScan;
uniform float uSuave; uniform float uEixo; uniform float uProg; uniform float uGlitch;
attribute float aSeed; attribute float aExtra; attribute vec3 aOrigem; varying float vBrilho;
float hash(float n) { return fract(sin(n * 12.9898) * 43758.5453); }
void main() {
  vec3 base = position;
  if (aExtra < 0.0) { // anel: orbita em torno de Y
    float a = uTempo * 0.5 * aExtra; float c = cos(a), s = sin(a);
    base = vec3(c * base.x - s * base.z, base.y, s * base.x + c * base.z);
  }
  vec3 p = mix(aOrigem, base, uProg);
  p += 0.012 * vec3(sin(uTempo * 2.0 + aSeed * 40.0), cos(uTempo * 1.7 + aSeed * 23.0), sin(uTempo * 1.3 + aSeed * 11.0));
  p.x += uGlitch * 0.18 * (step(0.7, hash(floor(p.y * 14.0) + floor(uTempo * 18.0))) - 0.3);
  float h = uEixo > 0.5 ? (position.x - ${X_MIN.toFixed(2)}) / ${X_LAR.toFixed(2)} : (position.y - ${Y_MIN.toFixed(2)}) / ${Y_ALT.toFixed(2)};
  float larg = mix(0.1, 0.3, uSuave);
  vBrilho = smoothstep(larg, 0.0, abs(h - uScan)) * mix(1.0, 0.6, uSuave);
  if (aExtra > 0.0) vBrilho = max(vBrilho, step(0.45, hash(aExtra - floor(uTempo * 3.0))) * 0.9); // código rolando
  vec4 mv = modelViewMatrix * vec4(p, 1.0);
  gl_PointSize = uTam * uPixel * (1.0 + 1.2 * vBrilho) / -mv.z;
  gl_Position = projectionMatrix * mv;
}`;
const FRAG = `
uniform vec3 uBase; uniform vec3 uAcento; uniform float uAlfa; varying float vBrilho;
void main() {
  float d = length(gl_PointCoord - 0.5);
  if (d > 0.5) discard;
  vec3 c = mix(uBase, uAcento, clamp(0.35 + vBrilho, 0.0, 1.0));
  gl_FragColor = vec4(c, uAlfa * (0.55 + 0.45 * vBrilho) * smoothstep(0.5, 0.3, d));
}`;

export type Cena = {
  quadro(t: number): void;
  tema(): void;
  dispose(): void;
};

// lança erro se não houver WebGL; onPerdeu avisa se o contexto cair depois
export function criarCena(el: HTMLElement, onPerdeu: () => void, variante = 0): Cena {
  const op = VARIANTES[variante] ?? VARIANTES[0];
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
  cam.position.set(0, 0.5, 7.2);
  cam.lookAt(0, 0.35, 0);

  const buf = amostrar(op);
  const pos = new Float32Array(buf.pos);
  // montagem: cada ponto parte de uma posição espalhada; senão a origem é o próprio ponto
  const origem = op.montagem
    ? Float32Array.from(pos, (v, i) => (i % 3 === 1 ? 0.35 : 0) + (Math.random() - 0.5) * 7)
    : pos;
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(pos, 3));
  geo.setAttribute("aOrigem", new BufferAttribute(origem, 3));
  geo.setAttribute("aSeed", new BufferAttribute(new Float32Array(buf.seed), 1));
  geo.setAttribute("aExtra", new BufferAttribute(new Float32Array(buf.extra), 1));
  const mat = new ShaderMaterial({
    vertexShader: VERT, fragmentShader: FRAG, transparent: true, depthWrite: false,
    uniforms: {
      uTempo: { value: 0 }, uScan: { value: 0 }, uTam: { value: op.tam }, uSuave: { value: op.suave ?? 0 }, uEixo: { value: op.eixoScan ?? 0 }, uProg: { value: 1 }, uGlitch: { value: 0 }, uPixel: { value: pixel },
      uBase: { value: new Color() }, uAcento: { value: new Color() }, uAlfa: { value: 1 },
    },
  });
  const pontos = new Points(geo, mat);
  cena.add(pontos);

  function tema() {
    const css = getComputedStyle(document.documentElement);
    const cor = (v: string) => new Color(css.getPropertyValue(v).trim() || "#888");
    const fundo = cor("--fundo");
    const escuro = fundo.r * 0.3 + fundo.g * 0.59 + fundo.b * 0.11 < 0.5;
    mat.uniforms.uBase.value.copy(cor("--texto"));
    mat.uniforms.uAcento.value.copy(cor("--acento"));
    mat.blending = escuro ? AdditiveBlending : NormalBlending;
    mat.uniforms.uAlfa.value = escuro ? 0.9 : 1;
    mat.needsUpdate = true;
  }
  tema();

  function tamanho() {
    const w = el.clientWidth || 320, h = el.clientHeight || 240;
    renderer.setSize(w, h, false);
    cam.aspect = w / h;
    cam.updateProjectionMatrix();
    mat.uniforms.uTam.value = op.tam * (h / 240);
  }
  tamanho();
  const ro = new ResizeObserver(tamanho);
  ro.observe(el);

  return {
    tema,
    quadro(t) {
      mat.uniforms.uTempo.value = t;
      mat.uniforms.uScan.value = (t * 0.25) % 1.4 - 0.2;
      if (op.montagem) { // ciclo de 8s: junta (0–3s), segura, desfaz (6–8s), glitch ao redor das transições
        const c = t % 8, e = (x: number) => x * x * (3 - 2 * x);
        mat.uniforms.uProg.value = c < 3 ? e(c / 3) : c < 6 ? 1 : 1 - e((c - 6) / 2);
        mat.uniforms.uGlitch.value = c > 5.8 || (c > 2.7 && c < 3.4) || c < 0.2 ? 1 : 0;
      }
      pontos.rotation.y = Math.sin(t * 0.25) * 0.6 - 0.3; // rotação lenta, vai e volta
      renderer.render(cena, cam);
    },
    dispose() {
      ro.disconnect();
      canvas.removeEventListener("webglcontextlost", onPerdeu);
      geo.dispose();
      mat.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
      canvas.remove();
    },
  };
}
