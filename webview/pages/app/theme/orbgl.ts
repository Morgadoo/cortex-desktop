/**
 * The voice orb as a glowing glass sphere, drawn with a WebGL fragment shader. It follows the
 * shading of DGriffin91's "glowy orb" (bevy_glowy_orb_tutorial): a hot core that glows where the
 * surface faces you (`pow(N·V, 10) · 50`), a Fresnel rim that reflects the surroundings, and
 * refraction through a bumpy surface, tone-mapped at the end.
 *
 * Here it is alive: the surroundings and the bump are procedural noise that moves with time, and
 * the voice drives it. The level of the microphone or of the answer being read swells the glow,
 * roughens the surface, speeds the swirl and pulses the size. Each phase has its own mood:
 * listening breathes with you, thinking swirls, speaking pulses with the voice, paused goes dim.
 *
 * `createGlowOrb` returns null where WebGL is unavailable; the CSS orb then stays.
 */

import { parseColor } from './contrast';
import { motion } from '../ui/motion';

export type OrbPhase = 'listening' | 'transcribing' | 'thinking' | 'acting' | 'speaking' | 'paused';

export interface GlowOrb {
  /** The loudness now, 0–1. */
  setLevel(level: number): void;
  setPhase(phase: OrbPhase): void;
  destroy(): void;
}

/** Both shaders yield to the system preference even if app animations are set to full. */
export function watchShaderMotion(update: (enabled: boolean) => void) {
  const system = matchMedia('(prefers-reduced-motion: reduce)');
  const sync = () => update(!system.matches && motion() === 'full');
  const observer = new MutationObserver(sync);
  observer.observe(document.documentElement, { attributeFilter: ['data-motion'] });
  system.addEventListener('change', sync);
  sync();
  return () => {
    observer.disconnect();
    system.removeEventListener('change', sync);
  };
}

/** The button owns the interaction and stays usable if the renderer goes away. */
export function voiceOrb(button: HTMLElement): GlowOrb {
  let glow: GlowOrb | null = null;
  let phase: OrbPhase = 'listening';
  let level = 0;
  const reset = () => {
    glow?.destroy();
    glow = null;
    button.classList.remove('gl');
    button.replaceChildren();
  };
  const unwatch = watchShaderMotion((enabled) => {
    if (!enabled) return reset();
    if (glow) return;
    const canvas = document.createElement('canvas');
    glow = createGlowOrb(canvas);
    if (!glow) return;
    const atmosphere = document.createElement('span');
    atmosphere.className = 'voice-atmosphere';
    canvas.className = 'voice-orb-gl';
    canvas.setAttribute('aria-hidden', 'true');
    canvas.addEventListener('webglcontextlost', () => {
      if (canvas.parentElement === button) reset();
    });
    button.append(atmosphere, canvas);
    button.classList.add('gl');
    glow.setPhase(phase);
    glow.setLevel(level);
  });
  return {
    setPhase(next) {
      phase = next;
      glow?.setPhase(next);
    },
    setLevel(next) {
      level = next;
      button.style.setProperty('--level', level.toFixed(2));
      glow?.setLevel(level);
    },
    destroy() {
      unwatch();
      reset();
    },
  };
}

const VERTEX = `
attribute vec2 aPos;
void main() { gl_Position = vec4(aPos, 0.0, 1.0); }
`;

/** Value noise, fBm and ACES tone mapping, shared by the orb and the Nebula backdrop. */
export const GLSL_NOISE = `
// A lattice point's value, by the permutation polynomial of Ashima's webgl-noise. Every step is
// whole numbers below 2^24, so exact in a float: each corner gets the same value from every cell
// that shares it, however the driver orders the arithmetic. (A hash of large float products, as
// before, could differ in its last bit between call sites on Direct3D, showing the noise's grid
// as square seams.)
float mod289(float x) {
  return x - floor(x * (1.0 / 289.0)) * 289.0;
}
float permute(float x) {
  return mod289((x * 34.0 + 10.0) * x);
}
float hash(vec3 p) {
  p = p - floor(p * (1.0 / 289.0)) * 289.0;
  // fract: a mod that lands one 289 off near a multiple still gives the same value.
  return fract(permute(permute(permute(p.x) + p.y) + p.z) * (1.0 / 289.0));
}

float noise(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash(i), hash(i + vec3(1, 0, 0)), f.x), mix(hash(i + vec3(0, 1, 0)), hash(i + vec3(1, 1, 0)), f.x), f.y),
             mix(mix(hash(i + vec3(0, 0, 1)), hash(i + vec3(1, 0, 1)), f.x), mix(hash(i + vec3(0, 1, 1)), hash(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}

float fbm(vec3 p) {
  float v = 0.0;
  float a = 0.5;
  for (int i = 0; i < 5; i++) {
    v += a * noise(p);
    p = p * 2.03 + vec3(1.7, 9.2, 3.1);
    a *= 0.5;
  }
  return v;
}

vec3 aces(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
`;

const FRAGMENT = `
precision highp float;
uniform vec2 uRes;
uniform float uTime;
uniform float uLevel;
uniform float uSwirl;
uniform float uDim;
uniform vec3 uColor;
// 0 on a dark theme, 1 on a light one (eased between when the theme changes).
uniform float uLight;

const float PI = 3.14159265359;
${GLSL_NOISE}
// Reflectance of a dielectric (glass) surface at an angle, as Blender's Fresnel node computes it:
// low where the surface faces you, rising to a full mirror at grazing angles.
float fresnelDielectric(float cosi, float eta) {
  float c = abs(cosi);
  float g = eta * eta - 1.0 + c * c;
  if (g <= 0.0) return 1.0;
  g = sqrt(g);
  float a = (g - c) / (g + c);
  float b = (c * (g + c) - 1.0) / (c * (g - c) + 1.0);
  return 0.5 * a * a * (1.0 + b * b);
}

vec3 rotY(vec3 v, float a) {
  float c = cos(a), s = sin(a);
  return vec3(c * v.x + s * v.z, v.y, -s * v.x + c * v.z);
}

// The surroundings the glass reflects and bends: a dark room with a soft key light, a warm
// bounce and slow drifting clouds of the orb's own colour, so it reads as glass on any theme.
vec3 env(vec3 d) {
  d = rotY(d, uTime * 0.07 * uSwirl);
  float sky = smoothstep(-0.2, 0.9, d.y);
  vec3 col = mix(vec3(0.02, 0.02, 0.03), vec3(0.18, 0.19, 0.24), sky);
  col += vec3(1.6, 1.5, 1.4) * pow(max(dot(d, normalize(vec3(-0.5, 0.7, 0.6))), 0.0), 24.0);
  col += vec3(0.9, 0.45, 0.2) * pow(max(dot(d, normalize(vec3(0.7, -0.2, 0.4))), 0.0), 10.0) * 0.6;
  // Noise on the direction itself (not its longitude), so there is no seam.
  float clouds = fbm(d * 2.6 + vec3(0.0, 0.0, uTime * 0.05 * uSwirl));
  col += uColor * smoothstep(0.45, 0.85, clouds) * 0.9;
  return col;
}

void main() {
  float s = min(uRes.x, uRes.y);
  vec2 p = (gl_FragCoord.xy - 0.5 * uRes) / (0.5 * s);
  // The orb fills the middle of the canvas; the rest is room for its light to spread.
  float radius = 0.3875 * (1.0 + uLevel * 0.10);
  float r = length(p);
  float px = 2.0 / s;
  // Distance from the centre in orb radii.
  float u = r / radius;

  // Outside: the light the orb casts around it, as the point light inside each orb does.
  vec3 halo = uColor * (0.10 + 0.55 * uLevel) * exp(-3.7 * max(u - 1.0, 0.0)) * uDim;
  // Bloom: the hot core's light spilling past the glass, as a lens shows a bright light; a tight
  // glow and a wide soft tail, swelling with the voice.
  vec3 bloom = uColor * (1.2 + 1.8 * uLevel) * (exp(-u * u * 1.1) + 0.35 * exp(-u * u * 0.45)) * uDim;
  vec3 around = aces(halo + bloom * 0.55);
  float aroundA = clamp(max(around.r, max(around.g, around.b)) * 1.25, 0.0, 1.0);
  if (r > radius + px) {
    // Premultiplied: the light adds onto whatever is behind the canvas.
    gl_FragColor = vec4(around, aroundA);
    return;
  }

  vec2 q = p / radius;
  vec3 N = normalize(vec3(q, sqrt(max(1.0 - dot(q, q), 0.0))));
  vec3 V = vec3(0.0, 0.0, 1.0);
  float NdotV = max(dot(N, V), 0.0001);
  float fresnel = pow(clamp(1.0 - NdotV, 0.0, 1.0), 5.0) * 2.0;

  // The hot core: where the surface faces you, as in the tutorial, swelling with the voice.
  float glow = pow(NdotV, 10.0) * (50.0 + 45.0 * uLevel);
  vec3 col = mix(vec3(0.0), uColor * 0.55, glow);

  // The bump: moving noise in place of the tutorial's texture, rougher when it is loud.
  vec3 Nr = rotY(N, uTime * 0.35 * uSwirl);
  float bump = fbm(Nr * vec3(3.2, 1.6, 3.2) + vec3(0.0, uTime * (0.25 + uLevel * 0.9) * uSwirl, 0.0));
  float bumpAmount = 1.2 + 2.4 * uLevel;

  vec3 reflection = env(reflect(-V, N));
  vec3 refraction = env(refract(-V, normalize(N + (bump - 0.5) * bumpAmount), 1.0 / 1.52));

  col = (col * refraction) + reflection * (fresnel + 0.05);
  // A glint of the key light on the glass, and a faint second one from the bounce.
  vec3 R = reflect(-V, N);
  col += vec3(1.4, 1.35, 1.3) * pow(max(dot(R, normalize(vec3(-0.5, 0.7, 0.6))), 0.0), 90.0);
  col += uColor * 0.6 * pow(max(dot(R, normalize(vec3(0.6, -0.55, 0.5))), 0.0), 40.0);
  col *= uDim;

  // The bloom lies over the glass too, so the rim glows instead of cutting the light off.
  vec3 inside = min(aces(col) + aces(bloom) * 0.22, vec3(1.0));
  // On a light theme the same orb, but its dark glass lets the page through: nearly clear at the
  // rim, deepening towards the centre as the glass thickens, while the glow, the swirls and the
  // glints stay. Premultiplied, so the colour (never above the alpha) still tints what shows
  // behind.
  float bright = max(inside.r, max(inside.g, inside.b));
  float depth = 0.18 + 0.72 * pow(NdotV, 1.2);
  float insideA = mix(1.0, clamp(depth + bright * 1.4, 0.0, 1.0), uLight);
  // Sheen, as on a dark glass sphere: soft light gathering at grazing angles along the
  // silhouette, fading inwards, a little brighter with the voice.
  float sheen = pow(1.0 - NdotV, 3.0) * (0.38 + 0.2 * uLevel) * uLight;
  vec3 sheenColor = mix(uColor, vec3(1.0), 0.65);
  vec4 glass = vec4(inside, insideA);
  glass = vec4(sheenColor * sheen + glass.rgb * (1.0 - sheen), sheen + glass.a * (1.0 - sheen));
  // The border: the glass's Fresnel reflection (IOR 1.45, Blender's default), a crisp edge that
  // mirrors the bright room where the surface turns away, clear where it faces you.
  float border = fresnelDielectric(NdotV, 1.45) * uLight;
  vec3 mirror = mix(vec3(0.97, 0.96, 1.0), sheenColor, 0.35);
  glass = vec4(mirror * border + glass.rgb * (1.0 - border), border + glass.a * (1.0 - border));
  float edge = 1.0 - smoothstep(radius - px, radius + px, r);
  gl_FragColor = vec4(mix(around, glass.rgb, edge), mix(aroundA, glass.a, edge));
}
`;

/** The tutorial's ember: (0.5, 0.1, 0.0). */
const EMBER: [number, number, number] = [0.5, 0.1, 0.0];

export function themeRgb(name: string): [number, number, number] | null {
  const c = parseColor(getComputedStyle(document.documentElement).getPropertyValue(name));
  return c && [c[0], c[1], c[2]];
}

/** The orb's colour now: the ember, or the theme's accent. */
function orbColor(): [number, number, number] {
  const accent = themeRgb('--accent');
  if (!accent) return EMBER;
  // The core multiplies the colour many times over, so a bright accent would burn to white: it is
  // brought to the ember's strength (its brightest channel at 0.5), keeping its hue.
  const peak = Math.max(...accent);
  return peak > 0 ? (accent.map((c) => (c * 0.5) / peak) as [number, number, number]) : EMBER;
}

function compile(gl: WebGLRenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type);
  if (!shader) return null;
  gl.shaderSource(shader, source);
  gl.compileShader(shader);
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    console.warn('orb shader:', gl.getShaderInfoLog(shader));
    return null;
  }
  return shader;
}

/**
 * A WebGL context on `canvas` running `fragment` over one full-canvas quad (drawn with
 * `gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)`); null where WebGL or the shader is not available.
 */
export function fullCanvasProgram(canvas: HTMLCanvasElement, fragment: string, options: WebGLContextAttributes): { gl: WebGLRenderingContext; program: WebGLProgram } | null {
  const gl = canvas.getContext('webgl', options) as WebGLRenderingContext | null;
  if (!gl) return null;
  const vs = compile(gl, gl.VERTEX_SHADER, VERTEX);
  const fs = compile(gl, gl.FRAGMENT_SHADER, fragment);
  if (!vs || !fs) return null;
  const program = gl.createProgram();
  if (!program) return null;
  gl.attachShader(program, vs);
  gl.attachShader(program, fs);
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  const buffer = gl.createBuffer();
  if (!buffer) return null;
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
  const aPos = gl.getAttribLocation(program, 'aPos');
  gl.enableVertexAttribArray(aPos);
  gl.vertexAttribPointer(aPos, 2, gl.FLOAT, false, 0, 0);
  return { gl, program };
}

/** Draws the orb into `canvas`, sized to its box; null where WebGL is not available. */
function createGlowOrb(canvas: HTMLCanvasElement): GlowOrb | null {
  const setup = fullCanvasProgram(canvas, FRAGMENT, { alpha: true, premultipliedAlpha: true, antialias: false });
  if (!setup) return null;
  const { gl, program } = setup;
  const u = (name: string) => gl.getUniformLocation(program, name);
  const uRes = u('uRes');
  const uTime = u('uTime');
  const uLevel = u('uLevel');
  const uSwirl = u('uSwirl');
  const uDim = u('uDim');
  const uColor = u('uColor');
  const uLight = u('uLight');
  gl.clearColor(0, 0, 0, 0);

  let target = 0;
  let level = 0;
  let phase: OrbPhase = 'listening';
  let swirl = 1;
  let dim = 1;
  let time = 0;
  let last = performance.now();
  let frame = 0;
  let color = orbColor();
  // The app's theme (Settings → Appearance), not only the system's.
  const isLight = () => document.documentElement.dataset.theme === 'light';
  let light = isLight() ? 1 : 0;

  const draw = (now: number) => {
    frame = requestAnimationFrame(draw);
    const dt = Math.min((now - last) / 1000, 0.1);
    last = now;
    // Each phase has its own pace and brightness, eased so changes glide.
    const waiting = phase === 'thinking' || phase === 'transcribing';
    const wantSwirl = waiting ? 2.4 : phase === 'acting' ? 3.2 : phase === 'speaking' ? 1.4 : phase === 'paused' ? 0.25 : 1;
    const wantDim = phase === 'paused' ? 0.45 : 1;
    swirl += (wantSwirl - swirl) * Math.min(dt * 3, 1);
    dim += (wantDim - dim) * Math.min(dt * 3, 1);
    light += ((isLight() ? 1 : 0) - light) * Math.min(dt * 4, 1);
    // Thinking has no voice to follow: a slow breath stands in for it.
    const want = waiting ? 0.18 + 0.12 * Math.sin(now / 420) : phase === 'acting' ? 0.4 + 0.2 * Math.sin(now / 150) : target;
    level += (want - level) * (want > level ? 0.35 : 0.12);
    time += dt * (1 + level * 1.5);
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.round(canvas.clientWidth * dpr);
    const hgt = Math.round(canvas.clientHeight * dpr);
    if (canvas.width !== w || canvas.height !== hgt) {
      canvas.width = w;
      canvas.height = hgt;
    }
    gl.viewport(0, 0, w, hgt);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.uniform2f(uRes, w, hgt);
    gl.uniform1f(uTime, time);
    gl.uniform1f(uLevel, level);
    gl.uniform1f(uSwirl, swirl);
    gl.uniform1f(uDim, dim);
    gl.uniform3f(uColor, color[0], color[1], color[2]);
    gl.uniform1f(uLight, light);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  };
  frame = requestAnimationFrame(draw);
  // The theme can change while the orb is open.
  const scheme = matchMedia('(prefers-color-scheme: dark)');
  const recolor = () => (color = orbColor());
  scheme.addEventListener('change', recolor);
  // And the app's own theme switch, whose accent can differ.
  const themeWatch = new MutationObserver(recolor);
  themeWatch.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'style'] });

  return {
    setLevel: (l) => (target = Math.max(0, Math.min(1, l))),
    setPhase: (p) => (phase = p),
    destroy: () => {
      cancelAnimationFrame(frame);
      scheme.removeEventListener('change', recolor);
      themeWatch.disconnect();
      gl.getExtension('WEBGL_lose_context')?.loseContext();
    },
  };
}
