// Moteur three.js du Cortex (porté de la maquette `obsidian_cortex.html`).
// Pointillisme cortical (~15 000 points) + occludeur invisible + graphe de notes + perles,
// réticule et étiquettes en surcouche. Aucune ressource distante, aucun HTML brut :
// les étiquettes sont créées avec createElement / textContent.
// Sobriété : ≤ 30 images/s, DPR plafonné, boucle arrêtée si masqué / hors écran,
// image fixe (rendu à la demande) si `prefers-reduced-motion`.

import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { clamp, evaluateBrainstem, evaluateCerebellum, evaluateHemisphere, lerp, mulberry32, type DustCloud } from "./anatomy";
import { edgeStates, ghostHubs, hopsFrom, labelNeighbors, placeLabels, type CortexGraph } from "./graph";

export type CortexMode = "cortex" | "graphe" | "isolation";

export interface CortexView {
  position: [number, number, number];
  target: [number, number, number];
}

export interface Overlay {
  crosshair: SVGGElement;
  chLeft: SVGLineElement;
  chRight: SVGLineElement;
  chTop: SVGLineElement;
  chBottom: SVGLineElement;
  reticle: SVGGElement;
  rings: SVGCircleElement[];
  connectors: SVGGElement;
  ghostCircles: SVGGElement;
  hoverRing: SVGGElement;
  hoverCircle: SVGCircleElement;
  primaryTag: HTMLElement;
  neighborLayer: HTMLElement;
  ghostLayer: HTMLElement;
  hoverTag: HTMLElement;
}

export interface CortexOptions {
  reducedMotion: boolean;
  active?: boolean;
  view?: CortexView;
  focus?: number;
  settings?: { mode: CortexMode; crosshair: boolean; rotate: boolean };
  /** Le nœud focal a changé (clic sur un nœud ou une étiquette). */
  onFocus: (index: number) => void;
  /** Clic sur le nœud déjà focal : ouvrir / fermer l'inspecteur. */
  onToggleInspector: () => void;
  /** Largeur réservée à droite (inspecteur ouvert, panneau de l'hôte). */
  rightInset: () => number;
  /** Largeur réservée à gauche (titre et compteurs de l'hôte). Le cerveau se centre et se met
   *  à l'échelle dans l'espace libre entre les deux réserves. */
  leftInset?: () => number;
}

export interface CortexEngine {
  focus(index: number, animate?: boolean): void;
  setMode(mode: CortexMode): void;
  /** Onde depuis un nœud (le focal par défaut) ; `soft` = activité d'un job, sans réveiller tout le cortex. */
  impulse(index?: number, soft?: boolean): void;
  setCrosshair(on: boolean): void;
  setAutoRotate(on: boolean): void;
  getView(): CortexView;
  resetView(): void;
  setReducedMotion(on: boolean): void;
  /** Met en pause / reprend le rendu sans perdre la position ni recharger la scène WebGL. */
  setActive(active: boolean): void;
  /** Redemande une image (ex. : réserves de l'hôte modifiées). */
  kick(): void;
  dispose(): void;
}

const FRAME_MS = 1000 / 30;
const MAX_DPR = 1.5;

function modeMix(mode: CortexMode) {
  if (mode === "graphe") return { brain: 0.36, graph: 1, iso: 0 };
  if (mode === "isolation") return { brain: 0.24, graph: 0.4, iso: 1 };
  return { brain: 1, graph: 0, iso: 0 };
}

const dustVS = /* glsl */ `
  attribute vec3 aNormal; attribute float aFold; attribute float aSize; attribute float aKind;
  uniform float uPixelRatio; uniform float uRimBoost; uniform vec3 uFocusPos;
  uniform vec3 uRippleOrigin; uniform float uRippleRadius; uniform float uRippleStrength;
  varying float vFold; varying float vDepthFactor; varying float vRim; varying float vKind; varying float vRipple; varying float vNearFocus;
  void main() {
    vec4 worldPos = modelMatrix * vec4(position, 1.0);
    vec4 mvPos = viewMatrix * worldPos;
    float viewDist = max(0.8, -mvPos.z);
    vDepthFactor = clamp(1.38 - viewDist * 0.21, 0.28, 1.0);
    vec3 N = normalize(mat3(modelMatrix) * aNormal);
    vec3 V = normalize(cameraPosition - worldPos.xyz);
    vRim = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.15) * uRimBoost;
    vNearFocus = exp(-pow(length(position - uFocusPos) / 0.56, 2.0));
    vRipple = 0.0;
    if (uRippleStrength > 0.001) vRipple = exp(-pow((length(position - uRippleOrigin) - uRippleRadius) / 0.24, 2.0)) * uRippleStrength;
    vFold = aFold; vKind = aKind;
    gl_PointSize = clamp(aSize * (1.0 + vRim * 0.22 + vRipple * 0.45) * uPixelRatio * (3.75 / viewDist), 1.0, 8.5);
    gl_Position = projectionMatrix * mvPos;
  }`;

const dustFS = /* glsl */ `
  uniform float uPassAlpha; uniform float uModeOpacity;
  varying float vFold; varying float vDepthFactor; varying float vRim; varying float vKind; varying float vRipple; varying float vNearFocus;
  void main() {
    float d = length(gl_PointCoord - vec2(0.5));
    if (d > 0.5) discard;
    float dotMask = smoothstep(0.5, 0.16, d);
    vec3 colSulcus = vec3(0.290, 0.314, 0.376);
    vec3 colGyrus = vec3(0.659, 0.690, 0.761);
    vec3 colAccent = vec3(0.647, 0.596, 1.0);
    vec3 col = mix(colSulcus, colGyrus, smoothstep(0.15, 0.85, vFold));
    if (vKind > 1.5) col = vec3(0.36, 0.39, 0.47);
    col *= (0.58 + 0.54 * vDepthFactor);
    col = mix(col, vec3(0.76, 0.79, 0.86), clamp(vRim * 0.42, 0.0, 0.42));
    col = mix(col, colAccent, clamp(vNearFocus * 0.28 + vRipple * 0.65, 0.0, 0.78));
    col += vec3(0.22, 0.21, 0.28) * vRipple;
    float alpha = dotMask * (0.34 + 0.50 * vFold + 0.22 * vRim) * (0.48 + 0.52 * vDepthFactor) * uModeOpacity * uPassAlpha;
    if (vKind > 1.5) alpha *= 0.48;
    alpha += dotMask * vRipple * 0.46 * uPassAlpha;
    if (alpha < 0.008) discard;
    gl_FragColor = vec4(col, clamp(alpha, 0.0, 0.92));
  }`;

const nodeVS = /* glsl */ `
  attribute float aIsHub; attribute float aHop; attribute float aLit;
  uniform float uPixelRatio; uniform float uModeGraphBoost; uniform float uModeIsolation;
  uniform vec3 uRippleOrigin; uniform float uRippleRadius; uniform float uRippleStrength;
  varying float vIsHub; varying float vHop; varying float vRipple; varying float vLit;
  void main() {
    vIsHub = aIsHub; vHop = aHop; vLit = aLit;
    vec4 mvPos = modelViewMatrix * vec4(position, 1.0);
    float viewDist = max(0.8, -mvPos.z);
    vRipple = 0.0;
    if (uRippleStrength > 0.001) vRipple = exp(-pow((length(position - uRippleOrigin) - uRippleRadius) / 0.28, 2.0)) * uRippleStrength;
    float sz = aIsHub > 0.5 ? 11.5 : 5.4;
    if (aHop < 0.5) sz = 14.0; else if (aHop < 1.5) sz = aIsHub > 0.5 ? 13.5 : 8.2;
    sz *= (1.0 + uModeGraphBoost * 0.22 + vRipple * 0.35 + aLit * 1.6);
    if (uModeIsolation > 0.5 && aHop > 2.5) sz *= 0.65;
    gl_PointSize = clamp(sz * uPixelRatio * (3.65 / viewDist), 2.0, 40.0);
    gl_Position = projectionMatrix * mvPos;
  }`;

const nodeFS = /* glsl */ `
  uniform float uPassAlpha; uniform float uActivePassAlpha; uniform float uModeGraphBoost; uniform float uModeIsolation;
  varying float vIsHub; varying float vHop; varying float vRipple; varying float vLit;
  void main() {
    float d = length(gl_PointCoord - vec2(0.5));
    if (d > 0.5) discard;
    vec3 colSat = vec3(0.486, 0.518, 0.588);
    vec3 colHub = vec3(0.671, 0.702, 0.769);
    vec3 colLav = vec3(0.647, 0.596, 1.0);
    // un nœud allumé par un job : petit cœur + halo doux
    float litScale = 1.0 + vLit * 1.6;
    float coreR = (vIsHub > 0.5 ? 0.25 : 0.34) / litScale;
    float core = smoothstep(coreR + 0.09, coreR - 0.04, d);
    float ring = vIsHub > 0.5 ? smoothstep(0.055, 0.015, abs(d * litScale - 0.42)) * 0.42 : 0.0;
    float halo = vLit * pow(max(0.0, 1.0 - d * 2.0), 2.2) * 0.75;
    vec3 col = vIsHub > 0.5 ? colHub : colSat;
    float op = (vIsHub > 0.5 ? 0.78 : 0.54) + uModeGraphBoost * 0.18;
    float passMul = uPassAlpha;
    if (vHop < 0.5) { col = vec3(1.0); op = 1.0; passMul = 1.0; }
    else if (vHop < 1.5) { col = mix(colLav, vec3(1.0), core * 0.42); op = 0.96; passMul = uActivePassAlpha; }
    else if (vHop < 2.5) { col = mix(col, colLav, 0.22); op = mix(op * 0.85, 0.65, uModeIsolation); }
    else { op *= mix(0.62, 0.08, uModeIsolation); }
    col = mix(col, colLav, clamp(vRipple * 0.8 + vLit * 0.6, 0.0, 0.85));
    op = clamp(op + vRipple * 0.45 + vLit * 0.5, 0.0, 1.0);
    float alpha = max(max(core, ring) * op, halo) * max(passMul, vLit);
    if (alpha < 0.01) discard;
    gl_FragColor = vec4(col, alpha);
  }`;

const edgeVS = /* glsl */ `
  attribute float aState;
  uniform vec3 uRippleOrigin; uniform float uRippleRadius; uniform float uRippleStrength;
  varying float vState; varying float vRipple;
  void main() {
    vState = aState; vRipple = 0.0;
    if (uRippleStrength > 0.001) vRipple = exp(-pow((length(position - uRippleOrigin) - uRippleRadius) / 0.26, 2.0)) * uRippleStrength;
    gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
  }`;

const edgeFS = /* glsl */ `
  uniform float uPassAlpha; uniform float uActivePassAlpha; uniform float uModeGraphBoost; uniform float uModeIsolation;
  varying float vState; varying float vRipple;
  void main() {
    vec3 grey = vec3(0.588, 0.620, 0.686);
    vec3 act = vec3(0.545, 0.486, 1.0);
    vec3 bright = vec3(0.76, 0.73, 1.0);
    vec3 col = grey;
    float alpha = 0.14 + uModeGraphBoost * 0.08;
    float passMul = uPassAlpha;
    if (vState > 1.5) { col = mix(act, bright, 0.22); alpha = 0.66 + uModeGraphBoost * 0.14; passMul = uActivePassAlpha; }
    else if (vState > 0.5) { col = mix(grey, act, 0.22); alpha = mix(0.18, 0.26, uModeIsolation) + uModeGraphBoost * 0.07; }
    else { alpha *= mix(1.0, 0.16, uModeIsolation); }
    col = mix(col, bright, clamp(vRipple * 0.85, 0.0, 0.9));
    alpha += vRipple * 0.48;
    float a = clamp(alpha * passMul, 0.0, 0.92);
    if (a < 0.006) discard;
    gl_FragColor = vec4(col, a);
  }`;

const pearlVS = /* glsl */ `
  attribute float aBright; uniform float uPixelRatio; varying float vBright;
  void main() {
    vBright = aBright;
    vec4 mvPos = modelViewMatrix * vec4(position, 1.0);
    gl_PointSize = clamp((3.2 + aBright * 2.4) * uPixelRatio * (3.6 / max(0.8, -mvPos.z)), 2.0, 9.0);
    gl_Position = projectionMatrix * mvPos;
  }`;

const pearlFS = /* glsl */ `
  uniform float uPassAlpha; varying float vBright;
  void main() {
    float d = length(gl_PointCoord - vec2(0.5));
    if (d > 0.5) discard;
    gl_FragColor = vec4(1.0, 1.0, 1.0, smoothstep(0.46, 0.12, d) * (0.55 + 0.45 * vBright) * uPassAlpha);
  }`;

type Uniforms = Record<string, THREE.IUniform>;

/** Deux passes : arrière (atténuée, derrière l'occludeur) et avant (nette). */
function twoPass(uniforms: Uniforms, vertexShader: string, fragmentShader: string, back: Uniforms, front: Uniforms) {
  const mk = (extra: Uniforms, depthFunc: THREE.DepthModes) =>
    new THREE.ShaderMaterial({ uniforms: { ...uniforms, ...extra }, vertexShader, fragmentShader, transparent: true, depthWrite: false, depthTest: true, depthFunc });
  return { back: mk(back, THREE.GreaterDepth), front: mk(front, THREE.LessEqualDepth) };
}

let occluderTemplates: THREE.BufferGeometry[] | null = null;

function buildOccluders(group: THREE.Group) {
  const mat = new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: true, depthTest: true });
  if (!occluderTemplates) {
    const hemi = (side: number) => {
      const geo = new THREE.IcosahedronGeometry(1, 4);
      const pos = geo.attributes.position;
      const cx = side * 0.46;
      for (let i = 0; i < pos.count; i++) {
        const p = evaluateHemisphere(side, pos.getX(i), pos.getY(i), pos.getZ(i), false);
        let sx = cx + (p.x - cx) * 0.855;
        sx = side > 0 ? Math.max(0.068, sx) : Math.min(-0.068, sx);
        pos.setXYZ(i, sx, 0.04 + (p.y - 0.04) * 0.855, -0.02 + (p.z + 0.02) * 0.855);
      }
      return geo;
    };
    const cereb = () => {
      const geo = new THREE.IcosahedronGeometry(1, 3);
      const pos = geo.attributes.position;
      for (let i = 0; i < pos.count; i++) {
        const p = evaluateCerebellum(pos.getX(i), pos.getY(i), pos.getZ(i), false);
        pos.setXYZ(i, p.x * 0.85, -0.71 + (p.y + 0.71) * 0.85, -0.8 + (p.z + 0.8) * 0.85);
      }
      return geo;
    };
    const stem = () => {
      const geo = new THREE.CylinderGeometry(1, 1, 1, 24, 24, false);
      const pos = geo.attributes.position;
      for (let i = 0; i < pos.count; i++) {
        const vx = pos.getX(i);
        const vz = pos.getZ(i);
        const p = evaluateBrainstem(clamp(pos.getY(i) + 0.5, 0, 1), Math.atan2(vz, vx), 0.84 * Math.min(1, Math.hypot(vx, vz)), false);
        pos.setXYZ(i, p.x, p.y, p.z);
      }
      return geo;
    };
    occluderTemplates = [hemi(-1), hemi(1), cereb(), stem()];
  }
  for (const tpl of occluderTemplates) {
    const m = new THREE.Mesh(tpl.clone(), mat);
    m.renderOrder = 1;
    group.add(m);
  }
}

export function createCortex(host: HTMLElement, graph: CortexGraph, dust: DustCloud, ov: Overlay, opts: CortexOptions): CortexEngine {
  const rng = mulberry32(7);
  let reduced = opts.reducedMotion;
  const mode = opts.settings?.mode ?? "cortex";
  const target = modeMix(mode);
  const st = {
    mode,
    target,
    cur: { ...target },
    occlusion: 0.82,
    autoRotate: opts.settings?.rotate ?? !reduced,
    crosshair: opts.settings?.crosshair ?? true,
    focus: opts.focus ?? graph.focus,
    hovered: -1,
    ripple: { on: false, radius: 0, strength: 0, max: 1, origin: new THREE.Vector3() },
  };

  // --- scène, caméra, rendu ---
  const scene = new THREE.Scene();
  const W0 = host.clientWidth || 800;
  const H0 = host.clientHeight || 600;
  const camera = new THREE.PerspectiveCamera(38, W0 / H0, 0.1, 60);
  const HOME_POS = new THREE.Vector3(2.85, 0.82, 3.35);
  const HOME_TARGET = new THREE.Vector3(0, -0.1, 0.04);
  camera.position.copy(HOME_POS);
  if (opts.view) camera.position.fromArray(opts.view.position);
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true, powerPreference: "low-power" });
  const dpr = () => Math.min(window.devicePixelRatio || 1, MAX_DPR);
  renderer.setClearColor(0x000000, 0);
  renderer.setPixelRatio(dpr());
  renderer.setSize(W0, H0);
  renderer.domElement.className = "cx-canvas";
  host.appendChild(renderer.domElement);

  const controls = new OrbitControls(camera, renderer.domElement);
  controls.enableDamping = true;
  controls.dampingFactor = 0.055;
  controls.rotateSpeed = 0.65;
  controls.zoomSpeed = 0.82;
  controls.enablePan = false;
  controls.minDistance = 1.65;
  controls.maxDistance = 7.8;
  controls.target.copy(HOME_TARGET);
  if (opts.view) controls.target.fromArray(opts.view.target);
  controls.autoRotateSpeed = 0.35;

  const spring = { on: false, pos: HOME_POS.clone(), target: HOME_TARGET.clone(), vPos: new THREE.Vector3(), vTarget: new THREE.Vector3() };
  let dragging = false;
  controls.addEventListener("start", () => {
    spring.on = false;
    dragging = true;
    kick();
  });
  controls.addEventListener("end", () => {
    dragging = false;
  });
  controls.addEventListener("change", () => kick());

  const brain = new THREE.Group();
  brain.position.set(0, 0.06, 0);
  scene.add(brain);
  buildOccluders(brain);

  // --- poussière corticale ---
  const dustGeo = new THREE.BufferGeometry();
  dustGeo.setAttribute("position", new THREE.BufferAttribute(dust.positions, 3));
  dustGeo.setAttribute("aNormal", new THREE.BufferAttribute(dust.normals, 3));
  dustGeo.setAttribute("aFold", new THREE.BufferAttribute(dust.folds, 1));
  dustGeo.setAttribute("aSize", new THREE.BufferAttribute(dust.sizes, 1));
  dustGeo.setAttribute("aKind", new THREE.BufferAttribute(dust.kinds, 1));
  const ripU = () => ({ uRippleOrigin: { value: new THREE.Vector3() }, uRippleRadius: { value: -1 }, uRippleStrength: { value: 0 } });
  const dustU: Uniforms = { uPixelRatio: { value: dpr() }, uModeOpacity: { value: 1 }, uRimBoost: { value: 1 }, uFocusPos: { value: new THREE.Vector3() }, ...ripU() };
  const dustMat = twoPass(dustU, dustVS, dustFS, { uPassAlpha: { value: 0.18 } }, { uPassAlpha: { value: 1 } });
  const dustBack = new THREE.Points(dustGeo, dustMat.back);
  dustBack.renderOrder = 2;
  const dustFront = new THREE.Points(dustGeo, dustMat.front);
  dustFront.renderOrder = 3;
  brain.add(dustBack, dustFront);

  // --- nœuds ---
  const { nodes, edges } = graph;
  const nN = nodes.length;
  const nodePos = new Float32Array(nN * 3);
  const nodeHub = new Float32Array(nN);
  const nodeHop = new Float32Array(nN).fill(3);
  const nodeLit = new Float32Array(nN);
  nodes.forEach((n, i) => {
    nodePos.set([n.pos.x, n.pos.y, n.pos.z], i * 3);
    nodeHub[i] = n.isHub ? 1 : 0;
  });
  const nodeGeo = new THREE.BufferGeometry();
  nodeGeo.setAttribute("position", new THREE.BufferAttribute(nodePos, 3));
  nodeGeo.setAttribute("aIsHub", new THREE.BufferAttribute(nodeHub, 1));
  nodeGeo.setAttribute("aHop", new THREE.BufferAttribute(nodeHop, 1));
  nodeGeo.setAttribute("aLit", new THREE.BufferAttribute(nodeLit, 1));
  const nodeU: Uniforms = { uPixelRatio: { value: dpr() }, uModeGraphBoost: { value: 0 }, uModeIsolation: { value: 0 }, ...ripU() };
  const nodeMat = twoPass(nodeU, nodeVS, nodeFS, { uPassAlpha: { value: 0.18 }, uActivePassAlpha: { value: 0.45 } }, { uPassAlpha: { value: 1 }, uActivePassAlpha: { value: 1 } });
  const nodeBack = new THREE.Points(nodeGeo, nodeMat.back);
  nodeBack.renderOrder = 2;
  const nodeFront = new THREE.Points(nodeGeo, nodeMat.front);
  nodeFront.renderOrder = 5;
  brain.add(nodeBack, nodeFront);

  // --- arêtes ---
  const nE = edges.length;
  const edgePos = new Float32Array(nE * 6);
  const edgeState = new Float32Array(nE * 2);
  edges.forEach((e, i) => {
    const a = nodes[e.a].pos;
    const b = nodes[e.b].pos;
    edgePos.set([a.x, a.y, a.z, b.x, b.y, b.z], i * 6);
  });
  const edgeGeo = new THREE.BufferGeometry();
  edgeGeo.setAttribute("position", new THREE.BufferAttribute(edgePos, 3));
  edgeGeo.setAttribute("aState", new THREE.BufferAttribute(edgeState, 1));
  const edgeU: Uniforms = { uModeGraphBoost: { value: 0 }, uModeIsolation: { value: 0 }, ...ripU() };
  const edgeMat = twoPass(edgeU, edgeVS, edgeFS, { uPassAlpha: { value: 0.18 }, uActivePassAlpha: { value: 0.36 } }, { uPassAlpha: { value: 1 }, uActivePassAlpha: { value: 1 } });
  const edgeBack = new THREE.LineSegments(edgeGeo, edgeMat.back);
  edgeBack.renderOrder = 2;
  const edgeFront = new THREE.LineSegments(edgeGeo, edgeMat.front);
  edgeFront.renderOrder = 4;
  brain.add(edgeBack, edgeFront);

  // --- perles qui glissent le long des arêtes ---
  const PEARLS = Math.min(75, Math.max(8, nE));
  const pearlPos = new Float32Array(PEARLS * 3);
  const pearlBright = new Float32Array(PEARLS);
  const pearls = Array.from({ length: PEARLS }, (_, i) => ({ edge: Math.floor(rng() * Math.max(1, nE)), t: rng(), speed: 0.16 + rng() * 0.24, dir: rng() < 0.5 ? 1 : -1, priority: i < 42 }));
  const pearlGeo = new THREE.BufferGeometry();
  pearlGeo.setAttribute("position", new THREE.BufferAttribute(pearlPos, 3));
  pearlGeo.setAttribute("aBright", new THREE.BufferAttribute(pearlBright, 1));
  const pearlMat = twoPass({ uPixelRatio: { value: dpr() } }, pearlVS, pearlFS, { uPassAlpha: { value: 0.28 } }, { uPassAlpha: { value: 1 } });
  const pearlBack = new THREE.Points(pearlGeo, pearlMat.back);
  pearlBack.renderOrder = 4;
  const pearlFront = new THREE.Points(pearlGeo, pearlMat.front);
  pearlFront.renderOrder = 6;
  if (nE > 0) brain.add(pearlBack, pearlFront);
  let activeEdges: number[] = [];
  const majorEdges = edges.flatMap((e, i) => (e.kind === "hub" || e.kind === "bridge" ? [i] : []));

  const updatePearls = (dt: number, speed: number) => {
    if (nE === 0) return;
    pearls.forEach((p, i) => {
      p.t += dt * p.speed * speed * p.dir;
      if (p.t > 1 || p.t < 0) {
        p.t = p.t > 1 ? 0 : 1;
        const pool = p.priority && activeEdges.length ? activeEdges : majorEdges;
        if (pool.length) p.edge = pool[Math.floor(rng() * pool.length)];
      }
      const e = edges[p.edge];
      const a = nodes[e.a].pos;
      const b = nodes[e.b].pos;
      pearlPos[i * 3] = lerp(a.x, b.x, p.t);
      pearlPos[i * 3 + 1] = lerp(a.y, b.y, p.t);
      pearlPos[i * 3 + 2] = lerp(a.z, b.z, p.t);
      pearlBright[i] = p.priority ? 1 : 0.45;
    });
    pearlGeo.attributes.position.needsUpdate = true;
    pearlGeo.attributes.aBright.needsUpdate = true;
  };

  const setHierarchy = (focus: number) => {
    const hops = hopsFrom(graph, focus);
    nodeHop.set(hops);
    nodeGeo.attributes.aHop.needsUpdate = true;
    const es = edgeStates(graph, hops);
    activeEdges = [];
    es.forEach((s, i) => {
      edgeState[i * 2] = s;
      edgeState[i * 2 + 1] = s;
      if (s === 2) activeEdges.push(i);
    });
    edgeGeo.attributes.aState.needsUpdate = true;
    pearls.forEach((p, i) => {
      if (p.priority && activeEdges.length) {
        p.edge = activeEdges[i % activeEdges.length];
        p.t = rng();
      } else if (majorEdges.length) p.edge = majorEdges[i % majorEdges.length];
    });
  };

  // --- surcouche : étiquettes des voisins, pôles fantômes ---
  // espace de noms SVG lu sur la surcouche (pas d'URL en dur dans l'UI)
  const svgNs = ov.connectors.namespaceURI;
  const svgEl = <T extends SVGElement>(tag: string) => document.createElementNS(svgNs, tag) as T;
  type Card = { node: number; el: HTMLButtonElement; line: SVGLineElement; dot: SVGCircleElement; w: number; h: number };
  let cards: Card[] = [];
  let ghosts: { node: number; el: HTMLButtonElement; circle: SVGCircleElement }[] = [];
  const clear = (el: Element) => {
    while (el.firstChild) el.removeChild(el.firstChild);
  };
  const labelButton = (cls: string, text: string, title: string, idx: number) => {
    const b = document.createElement("button");
    b.type = "button";
    b.className = cls;
    b.textContent = text;
    b.title = title;
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      api.focus(idx, true);
      opts.onFocus(idx);
    });
    return b;
  };
  const rebuildOverlay = (focus: number) => {
    clear(ov.neighborLayer);
    clear(ov.connectors);
    clear(ov.ghostLayer);
    clear(ov.ghostCircles);
    const nb = labelNeighbors(graph, focus);
    cards = nb.map((i) => {
      const el = labelButton("cx-neighbor", nodes[i].short, nodes[i].label, i);
      ov.neighborLayer.appendChild(el);
      const line = svgEl<SVGLineElement>("line");
      line.setAttribute("stroke", "rgba(139, 124, 255, 0.46)");
      line.setAttribute("stroke-width", "0.85");
      const dot = svgEl<SVGCircleElement>("circle");
      dot.setAttribute("r", "2.8");
      dot.setAttribute("fill", "#a598ff");
      ov.connectors.append(line, dot);
      return { node: i, el, line, dot, w: 84, h: 24 };
    });
    requestAnimationFrame(() => {
      const pr = ov.primaryTag.getBoundingClientRect();
      primarySize.w = pr.width || 210;
      primarySize.h = pr.height || 30;
      for (const c of cards) {
        const r = c.el.getBoundingClientRect();
        c.w = Math.max(54, r.width);
        c.h = Math.max(22, r.height);
      }
      kick();
    });
    ghosts = ghostHubs(graph, focus, nb).map((i) => {
      const el = labelButton("cx-ghost", nodes[i].short, nodes[i].label, i);
      ov.ghostLayer.appendChild(el);
      const circle = svgEl<SVGCircleElement>("circle");
      circle.setAttribute("r", "8.5");
      circle.setAttribute("fill", "none");
      circle.setAttribute("stroke", "rgba(168, 176, 194, 0.24)");
      circle.setAttribute("stroke-width", "0.75");
      ov.ghostCircles.appendChild(circle);
      return { node: i, el, circle };
    });
  };

  const primarySize = { w: 210, h: 30 };
  const cvSize = { w: W0, h: H0 };
  let hoverVisible = false;
  const proj = nodes.map(() => ({ x: 0, y: 0, visible: false, camDist: 99 }));
  const tmp = new THREE.Vector3();
  const set = (el: Element, attrs: Record<string, string | number>) => {
    for (const k in attrs) el.setAttribute(k, typeof attrs[k] === "number" ? (attrs[k] as number).toFixed(1) : (attrs[k] as string));
  };
  const show = (el: HTMLElement | SVGElement, on: boolean | number) => {
    if (el instanceof HTMLElement) el.style.opacity = String(Number(on));
    else el.setAttribute("opacity", String(Number(on)));
  };

  const updateOverlay = () => {
    const W = cvSize.w || renderer.domElement.clientWidth;
    const H = cvSize.h || renderer.domElement.clientHeight;
    brain.updateMatrixWorld(false);
    nodes.forEach((n, i) => {
      tmp.set(n.pos.x, n.pos.y, n.pos.z).applyMatrix4(brain.matrixWorld);
      const c = proj[i];
      c.camDist = tmp.distanceTo(camera.position);
      tmp.project(camera);
      c.x = (tmp.x * 0.5 + 0.5) * W;
      c.y = (-tmp.y * 0.5 + 0.5) * H;
      c.visible = tmp.z >= -1 && tmp.z <= 1;
    });
    const right = W - opts.rightInset();
    const fp = proj[st.focus];
    const fx = fp?.x ?? 0;
    const fy = fp?.y ?? 0;
    const left = opts.leftInset?.() ?? 0;
    const minLeft = Math.min(left + 12, Math.max(12, right - 12));
    if (fp?.visible) {
      show(ov.reticle, 1);
      for (const r of ov.rings) set(r, { cx: fx, cy: fy });
      if (st.crosshair) {
        const gap = 36;
        show(ov.crosshair, 1);
        set(ov.chLeft, { x1: left, y1: fy, x2: Math.max(left, fx - gap), y2: fy });
        set(ov.chRight, { x1: Math.min(right, fx + gap), y1: fy, x2: right, y2: fy });
        set(ov.chTop, { x1: fx, y1: 0, x2: fx, y2: Math.max(0, fy - gap) });
        set(ov.chBottom, { x1: fx, y1: Math.min(H, fy + gap), x2: fx, y2: H });
      } else show(ov.crosshair, 0);
      const pw = primarySize.w;
      const ph = primarySize.h;
      let px = fx + 36;
      if (px + pw > right - 12) px = fx - pw - 36;
      const tagMinX = Math.min(minLeft, Math.max(12, right - 12 - pw));
      px = clamp(px, tagMinX, Math.max(tagMinX, right - 12 - pw));
      const py = clamp(fy - ph - 22, 12, H - 76 - ph);
      show(ov.primaryTag, 1);
      ov.primaryTag.style.transform = `translate3d(${px.toFixed(1)}px, ${py.toFixed(1)}px, 0)`;
      const vis = cards.filter((c) => proj[c.node].visible);
      cards.forEach((c) => {
        if (!proj[c.node].visible) {
          show(c.el, 0);
          show(c.line, 0);
          show(c.dot, 0);
        }
      });
      const boxes = placeLabels(
        vis.map((c) => ({ nx: proj[c.node].x, ny: proj[c.node].y, w: c.w, h: c.h })),
        fx,
        fy,
        { x: px, y: py, w: pw, h: ph },
        { minX: minLeft, maxX: Math.max(minLeft + 80, right - 12), minY: 12, maxY: H - 72 },
      );
      boxes.forEach((b, i) => {
        const c = vis[i];
        const p = proj[c.node];
        show(c.el, 1);
        c.el.style.transform = `translate3d(${b.x.toFixed(1)}px, ${b.y.toFixed(1)}px, 0)`;
        show(c.line, 1);
        set(c.line, { x1: p.x, y1: p.y, x2: clamp(p.x, b.x, b.x + b.w), y2: clamp(p.y, b.y, b.y + b.h) });
        show(c.dot, 1);
        set(c.dot, { cx: p.x, cy: p.y });
      });
    } else {
      show(ov.reticle, 0);
      show(ov.crosshair, 0);
      show(ov.primaryTag, 0);
      cards.forEach((c) => [c.el, c.line, c.dot].forEach((e) => show(e, 0)));
    }
    const ghostVis = st.mode === "isolation" ? 0.16 : 1;
    for (const g of ghosts) {
      const p = proj[g.node];
      const hidden = !p.visible || p.x < left + 24 || p.x > right - 50 || p.y < 20 || p.y > H - 80 || Math.hypot(p.x - fx, p.y - fy) < 92;
      if (hidden) {
        show(g.el, 0);
        show(g.circle, 0);
      } else {
        show(g.el, ghostVis);
        g.el.style.transform = `translate3d(${(p.x - 24).toFixed(1)}px, ${(p.y + 11).toFixed(1)}px, 0)`;
        show(g.circle, 0.85 * ghostVis);
        set(g.circle, { cx: p.x, cy: p.y });
      }
    }
    const hp = st.hovered >= 0 && st.hovered !== st.focus ? proj[st.hovered] : null;
    if (hp?.visible) {
      show(ov.hoverRing, 1);
      set(ov.hoverCircle, { cx: hp.x, cy: hp.y });
      ov.hoverTag.textContent = nodes[st.hovered].label;
      ov.hoverTag.style.transform = `translate3d(${(hp.x + 14).toFixed(1)}px, ${(hp.y - 14).toFixed(1)}px, 0)`;
      if (!hoverVisible) {
        hoverVisible = true;
        ov.hoverTag.classList.add("visible");
      }
    } else {
      show(ov.hoverRing, 0);
      if (hoverVisible) {
        hoverVisible = false;
        ov.hoverTag.classList.remove("visible");
      }
    }
  };

  // --- sélection 3D → 2D ---
  const pick = (clientX: number, clientY: number, radius: number) => {
    const rect = renderer.domElement.getBoundingClientRect();
    const mx = clientX - rect.left;
    const my = clientY - rect.top;
    let best = -1;
    let score = Infinity;
    proj.forEach((p, i) => {
      if (!p.visible) return;
      const d = Math.hypot(p.x - mx, p.y - my);
      if (d <= (nodes[i].isHub ? radius + 4 : radius)) {
        const s = d * 0.55 + p.camDist * 3.8;
        if (s < score) [score, best] = [s, i];
      }
    });
    return best;
  };
  let downX = 0;
  let downY = 0;
  let moveFrame = 0;
  let lastPointerX = 0;
  let lastPointerY = 0;
  const onMove = (e: PointerEvent) => {
    lastPointerX = e.clientX;
    lastPointerY = e.clientY;
    if (moveFrame) return;
    moveFrame = requestAnimationFrame(() => {
      moveFrame = 0;
      if (disposed) return;
      const hit = dragging ? -1 : pick(lastPointerX, lastPointerY, 14);
      if (hit !== st.hovered) {
        st.hovered = hit;
        renderer.domElement.style.cursor = hit >= 0 ? "pointer" : "grab";
        kick();
      }
    });
  };
  const onLeave = () => {
    cancelAnimationFrame(moveFrame);
    moveFrame = 0;
    st.hovered = -1;
    renderer.domElement.style.cursor = "grab";
    kick();
  };
  const onDown = (e: PointerEvent) => {
    downX = e.clientX;
    downY = e.clientY;
  };
  const onUp = (e: PointerEvent) => {
    if (Math.hypot(e.clientX - downX, e.clientY - downY) >= 6) return;
    const hit = pick(e.clientX, e.clientY, 17);
    if (hit < 0) return;
    if (hit === st.focus) opts.onToggleInspector();
    else {
      api.focus(hit, true);
      opts.onFocus(hit);
    }
  };
  const cv = renderer.domElement;
  cv.addEventListener("pointermove", onMove, { passive: true });
  cv.addEventListener("pointerleave", onLeave);
  cv.addEventListener("pointerdown", onDown);
  cv.addEventListener("pointerup", onUp);

  // --- boucle ---
  const setUniforms = () => {
    dustU.uModeOpacity.value = st.cur.brain;
    dustU.uRimBoost.value = 1 + st.cur.iso * 0.85;
    for (const u of [nodeU, edgeU]) {
      u.uModeGraphBoost.value = st.cur.graph;
      u.uModeIsolation.value = st.cur.iso;
    }
    const rear = 1 - st.occlusion;
    const activeRear = lerp(1, 0.34, st.occlusion);
    dustMat.back.uniforms.uPassAlpha.value = rear;
    nodeMat.back.uniforms.uPassAlpha.value = rear;
    nodeMat.back.uniforms.uActivePassAlpha.value = activeRear;
    edgeMat.back.uniforms.uPassAlpha.value = rear;
    edgeMat.back.uniforms.uActivePassAlpha.value = activeRear;
    pearlMat.back.uniforms.uPassAlpha.value = lerp(1, 0.24, st.occlusion);
    for (const u of [dustU, nodeU, edgeU]) {
      (u.uRippleOrigin.value as THREE.Vector3).copy(st.ripple.origin);
      u.uRippleRadius.value = st.ripple.radius;
      u.uRippleStrength.value = st.ripple.strength;
    }
  };

  /** Avance l'état ; renvoie vrai s'il reste quelque chose à animer. */
  // Cadrage : centre le cerveau dans l'espace libre (entre les réserves gauche / droite de l'hôte)
  // et le réduit si cet espace est étroit. Décalage de vue + zoom caméra, amortis (pas de saut
  // quand l'inspecteur s'ouvre). Le cerveau occupe ~0,86 × la hauteur en largeur à zoom 1.
  const fit = { ox: 0, zoom: 1, lastW: 0, lastH: 0, lastOx: NaN, lastZoom: NaN };
  const reframe = (dt: number): boolean => {
    const W = cvSize.w || host.clientWidth, H = cvSize.h || host.clientHeight;
    if (!W || !H) return false;
    const L = opts.leftInset?.() ?? 0, R = opts.rightInset();
    const free = Math.max(1, W - L - R);
    const tOx = (R - L) / 2;
    const tZoom = Math.min(1, Math.max(0.6, free / (H * 0.86)));
    const k = reduced || !dt ? 1 : 1 - Math.exp(-dt * 9);
    fit.ox += (tOx - fit.ox) * k;
    fit.zoom += (tZoom - fit.zoom) * k;
    const settled = Math.abs(tOx - fit.ox) < 0.5 && Math.abs(tZoom - fit.zoom) < 0.002;
    if (settled) {
      fit.ox = tOx;
      fit.zoom = tZoom;
    }
    if (fit.lastW !== W || fit.lastH !== H || fit.lastOx !== fit.ox || fit.lastZoom !== fit.zoom) {
      fit.lastW = W;
      fit.lastH = H;
      fit.lastOx = fit.ox;
      fit.lastZoom = fit.zoom;
      camera.zoom = fit.zoom;
      camera.setViewOffset(W, H, fit.ox, 0, W, H);
      camera.updateProjectionMatrix();
    }
    return !settled;
  };

  const sDiff = new THREE.Vector3();
  const sTmp = new THREE.Vector3();
  const sVel = new THREE.Vector3();
  const step = (dt: number): boolean => {
    let busy = reframe(dt);
    const rate = reduced ? 1 : Math.min(1, dt * 5.2);
    for (const k of ["brain", "graph", "iso"] as const) {
      st.cur[k] += (st.target[k] - st.cur[k]) * rate;
      if (Math.abs(st.target[k] - st.cur[k]) > 0.002) busy = true;
    }
    if (st.ripple.on) {
      st.ripple.radius += dt * 2.15;
      st.ripple.strength = Math.max(0, st.ripple.max * (1 - st.ripple.radius / 2.75));
      if (st.ripple.strength <= 0.001) {
        st.ripple.on = false;
        st.ripple.strength = 0;
      } else busy = true;
    }
    let lit = false;
    for (let i = 0; i < nN; i++) {
      if (nodeLit[i] > 0) {
        nodeLit[i] = Math.max(0, nodeLit[i] - dt * 0.45);
        lit = true;
      }
    }
    if (lit) {
      nodeGeo.attributes.aLit.needsUpdate = true;
      busy = true;
    }
    if (spring.on) {
      const omega = 5.6;
      const e = Math.exp(-omega * dt);
      const springTo = (cur: THREE.Vector3, goal: THREE.Vector3, vel: THREE.Vector3) => {
        sDiff.copy(cur).sub(goal);
        sTmp.copy(vel).addScaledVector(sDiff, omega).multiplyScalar(dt);
        sVel.copy(sTmp).multiplyScalar(omega);
        vel.sub(sVel).multiplyScalar(e);
        cur.copy(goal).add(sDiff.add(sTmp).multiplyScalar(e));
      };
      springTo(camera.position, spring.pos, spring.vPos);
      springTo(controls.target, spring.target, spring.vTarget);
      if (camera.position.distanceTo(spring.pos) < 0.004 && controls.target.distanceTo(spring.target) < 0.004) {
        spring.on = false;
        spring.vPos.set(0, 0, 0);
        spring.vTarget.set(0, 0, 0);
      } else busy = true;
    }
    controls.autoRotate = st.autoRotate && !reduced && !dragging && !spring.on;
    if (!reduced && (controls.autoRotate || busy || dragging)) {
      updatePearls(dt, 1 + st.ripple.strength * 1.6);
    }
    controls.update();
    setUniforms();
    return busy || controls.autoRotate || dragging;
  };

  let raf = 0;
  /** Filet de sécurité : WebKit (fenêtre transparente + vibrancy) peut cesser de servir
   *  requestAnimationFrame tant qu'il n'y a pas d'entrée utilisateur ; ce minuteur relance
   *  alors l'image suivante pour que l'animation continue sans bouger la souris. */
  let fallback = 0;
  const schedule = () => {
    raf = requestAnimationFrame(frame);
    if (!fallback) {
      fallback = window.setTimeout(() => {
        fallback = 0;
        if (!raf) return;
        cancelAnimationFrame(raf);
        raf = 0;
        frame(performance.now());
      }, FRAME_MS * 3);
    }
  };
  const unschedule = () => {
    cancelAnimationFrame(raf);
    raf = 0;
    clearTimeout(fallback);
    fallback = 0;
  };
  let last = 0;
  let acc = 0;
  let active = opts.active ?? true;
  let visible = true;
  let disposed = false;
  let inFrame = false;
  const frame = (now: number) => {
    raf = 0;
    clearTimeout(fallback);
    fallback = 0;
    if (disposed || !active || !visible || document.hidden) return;
    const elapsed = last ? now - last : FRAME_MS;
    last = now;
    acc += elapsed;
    if (acc < FRAME_MS - 1) {
      schedule();
      return;
    }
    const dt = Math.min(acc / 1000, 0.05);
    acc = 0;
    // controls.update() émet « change » : sans ce verrou, kick() lancerait une 2e boucle à chaque image
    inFrame = true;
    let more = false;
    try {
      more = step(dt);
      renderer.render(scene, camera);
      updateOverlay();
    } finally {
      inFrame = false;
    }
    if (more || pending) {
      pending = false;
      schedule();
    } else last = 0;
  };
  /** Une demande d'image venue de l'extérieur pendant une image est reportée à la suivante. */
  let pending = false;
  /** Demande au moins une image (et relance la boucle si l'animation n'est pas finie). */
  function kick() {
    if (disposed || !active) return;
    if (inFrame) {
      pending = true;
      return;
    }
    if (raf) return;
    schedule();
  }

  const syncLayout = (): boolean => {
    const r = host.getBoundingClientRect();
    const w = Math.round(r.width) || host.clientWidth;
    const h = Math.round(r.height) || host.clientHeight;
    if (!w || !h) return false;
    const resized = cvSize.w !== w || cvSize.h !== h;
    cvSize.w = w;
    cvSize.h = h;
    const pr = ov.primaryTag.getBoundingClientRect();
    if (pr.width) primarySize.w = pr.width;
    if (pr.height) primarySize.h = pr.height;
    camera.aspect = w / h;
    reframe(0);
    if (resized) {
      renderer.setPixelRatio(dpr());
      renderer.setSize(w, h);
      for (const u of [dustU, nodeU, pearlMat.back.uniforms, pearlMat.front.uniforms]) u.uPixelRatio.value = dpr();
    }
    return true;
  };

  const renderNow = () => {
    if (disposed) return;
    inFrame = true;
    try {
      reframe(0);
      const prevAuto = controls.autoRotate;
      controls.autoRotate = false;
      controls.update();
      controls.autoRotate = prevAuto;
      setUniforms();
      renderer.render(scene, camera);
      updateOverlay();
    } finally {
      inFrame = false;
    }
  };

  const ro = new ResizeObserver(() => {
    if (!active) return;
    if (!syncLayout()) return;
    renderNow();
    kick();
  });
  ro.observe(host);
  const io = new IntersectionObserver(([e]) => {
    visible = e.isIntersecting;
    if (visible && active) kick();
  });
  io.observe(host);
  const onVis = () => {
    if (!document.hidden && active) {
      last = 0;
      kick();
    }
  };
  document.addEventListener("visibilitychange", onVis);

  const api: CortexEngine = {
    focus(index, animate = true) {
      if (!nodes[index]) return;
      st.focus = index;
      const n = nodes[index];
      setHierarchy(index);
      (dustU.uFocusPos.value as THREE.Vector3).set(n.pos.x, n.pos.y, n.pos.z);
      rebuildOverlay(index);
      if (animate) {
        const world = new THREE.Vector3(n.pos.x, n.pos.y, n.pos.z).add(brain.position);
        const out = new THREE.Vector3(n.pos.x, n.pos.y, n.pos.z);
        if (out.lengthSq() < 0.08) out.set(0.6, 0.3, 0.8);
        out.normalize();
        spring.pos.copy(world).addScaledVector(out, 3.55);
        spring.pos.y = clamp(spring.pos.y + 0.35, -1.2, 2.5);
        spring.target.copy(world).multiplyScalar(0.42);
        if (reduced) {
          camera.position.copy(spring.pos);
          controls.target.copy(spring.target);
        } else spring.on = true;
      }
      kick();
    },
    setMode(mode) {
      st.mode = mode;
      st.target = modeMix(mode);
      kick();
    },
    impulse(index = st.focus, soft = false) {
      const n = nodes[index];
      if (!n) return;
      if (soft) {
        nodeLit[index] = 1;
        nodeGeo.attributes.aLit.needsUpdate = true;
      }
      if (reduced) {
        kick();
        return;
      }
      st.ripple.origin.set(n.pos.x, n.pos.y, n.pos.z);
      st.ripple.radius = 0;
      st.ripple.max = soft ? 0.55 : 1;
      st.ripple.strength = st.ripple.max;
      st.ripple.on = true;
      kick();
    },
    setCrosshair(on) {
      st.crosshair = on;
      kick();
    },
    setAutoRotate(on) {
      st.autoRotate = on;
      kick();
    },
    getView() {
      return {
        position: [camera.position.x, camera.position.y, camera.position.z],
        target: [controls.target.x, controls.target.y, controls.target.z],
      };
    },
    resetView() {
      spring.pos.copy(HOME_POS);
      spring.target.copy(HOME_TARGET);
      if (reduced) {
        camera.position.copy(HOME_POS);
        controls.target.copy(HOME_TARGET);
      } else spring.on = true;
      kick();
    },
    setReducedMotion(on) {
      reduced = on;
      kick();
    },
    setActive(next) {
      if (active === next) return;
      active = next;
      last = 0;
      acc = 0;
      if (!active) {
        unschedule();
        cancelAnimationFrame(moveFrame);
        moveFrame = 0;
        return;
      }
      visible = true;
      syncLayout();
      renderNow();
      kick();
    },
    kick,
    dispose() {
      disposed = true;
      unschedule();
      cancelAnimationFrame(moveFrame);
      ro.disconnect();
      io.disconnect();
      document.removeEventListener("visibilitychange", onVis);
      cv.removeEventListener("pointermove", onMove);
      cv.removeEventListener("pointerleave", onLeave);
      cv.removeEventListener("pointerdown", onDown);
      cv.removeEventListener("pointerup", onUp);
      controls.dispose();
      scene.traverse((o) => {
        const m = o as THREE.Mesh;
        m.geometry?.dispose();
        const mats = Array.isArray(m.material) ? m.material : m.material ? [m.material] : [];
        mats.forEach((x) => x.dispose());
      });
      renderer.dispose();
      renderer.forceContextLoss();
      cv.remove();
      [ov.neighborLayer, ov.connectors, ov.ghostLayer, ov.ghostCircles].forEach(clear);
    },
  };

  api.focus(st.focus, false);
  reframe(0);
  if (active) {
    syncLayout();
    renderNow();
    kick();
  }
  return api;
}
