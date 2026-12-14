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
const PONTOS = 6000;
const Y_MIN = -0.55, Y_ALT = 2.0;

function rnd(a: number) { return (Math.random() - 0.5) * a; }

// pontos nas faces (peso pela área) e nas 12 arestas de cada caixa
function amostrar(): { pos: Float32Array; seed: Float32Array } {
  const pos = new Float32Array(PONTOS * 3);
  const seed = new Float32Array(PONTOS);
  const area = CAIXAS.map(([w, h, d]) => 2 * (w * h + w * d + h * d));
  const soma = area.reduce((a, b) => a + b, 0);
  for (let i = 0; i < PONTOS; i++) {
    let r = Math.random() * soma, k = 0;
    while (k < CAIXAS.length - 1 && r > area[k]) r -= area[k++];
    const [w, h, d, x, y, z] = CAIXAS[k];
    const p = [rnd(w), rnd(h), rnd(d)];
    if (Math.random() < 0.4) {
      // aresta: fixa 2 eixos nos extremos
      const livre = Math.floor(Math.random() * 3);
      const e = [w, h, d];
      for (let a = 0; a < 3; a++) if (a !== livre) p[a] = Math.sign(Math.random() - 0.5) * e[a] / 2;
    } else {
      // face: fixa 1 eixo, escolhido pela área da face
      const e = [w, h, d];
      const fa = [h * d, w * d, w * h];
      let q = Math.random() * (fa[0] + fa[1] + fa[2]), a = 0;
      while (a < 2 && q > fa[a]) q -= fa[a++];
      p[a] = Math.sign(Math.random() - 0.5) * e[a] / 2;
    }
    pos.set([p[0] + x, p[1] + y, p[2] + z], i * 3);
    seed[i] = Math.random();
  }
  return { pos, seed };
}

const VERT = `
uniform float uTempo; uniform float uTam; uniform float uPixel; uniform float uScan;
attribute float aSeed; varying float vBrilho;
void main() {
  vec3 p = position;
  p += 0.012 * vec3(sin(uTempo * 2.0 + aSeed * 40.0), cos(uTempo * 1.7 + aSeed * 23.0), sin(uTempo * 1.3 + aSeed * 11.0));
  float h = (position.y - ${Y_MIN.toFixed(2)}) / ${Y_ALT.toFixed(2)};
  vBrilho = smoothstep(0.1, 0.0, abs(h - uScan));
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
export function criarCena(el: HTMLElement, onPerdeu: () => void): Cena {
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

  const { pos, seed } = amostrar();
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(pos, 3));
  geo.setAttribute("aSeed", new BufferAttribute(seed, 1));
  const mat = new ShaderMaterial({
    vertexShader: VERT, fragmentShader: FRAG, transparent: true, depthWrite: false,
    uniforms: {
      uTempo: { value: 0 }, uScan: { value: 0 }, uTam: { value: 11 }, uPixel: { value: pixel },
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
    mat.uniforms.uTam.value = 11 * (h / 240);
  }
  tamanho();
  const ro = new ResizeObserver(tamanho);
  ro.observe(el);

  return {
    tema,
    quadro(t) {
      mat.uniforms.uTempo.value = t;
      mat.uniforms.uScan.value = (t * 0.25) % 1.4 - 0.2;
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
