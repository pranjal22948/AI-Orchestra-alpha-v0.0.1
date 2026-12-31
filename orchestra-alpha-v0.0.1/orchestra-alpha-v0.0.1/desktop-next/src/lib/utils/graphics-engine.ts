// SPDX-License-Identifier: Apache-2.0
// AI Orchestra Omega Infinity — V17.5 High-Performance GPU Capability & WebGL2 Shader Engine
// Lightweight zero-dependency GLSL ES 3.00 pipeline inspired by OGL / twgl.js conventions
// with automatic Canvas2D/CSS fallback and graceful webglcontextlost recovery.

export interface GraphicsCapabilities {
  webgl2: boolean;
  webgl1: boolean;
  hardwareAccelerated: boolean;
  renderer: string;
  vendor: string;
  maxTextureSize: number;
  refreshRateHz: number;
}

const SOFTWARE_RENDERER_RE = /swiftshader|llvmpipe|softpipe|mesa\s+offscreen|basic\s+render|microsoft\s+basic/i;

let cachedCaps: GraphicsCapabilities | null = null;

/**
 * Probe actual WebGL2/WebGL1 hardware acceleration and active GPU renderer string.
 * Never fabricates hardware acceleration: explicitly flags SwiftShader/llvmpipe as software.
 */
export function detectGraphicsCapabilities(): GraphicsCapabilities {
  if (cachedCaps) return cachedCaps;
  const fallback: GraphicsCapabilities = {
    webgl2: false,
    webgl1: false,
    hardwareAccelerated: false,
    renderer: 'Canvas2D / Software',
    vendor: 'Unknown',
    maxTextureSize: 0,
    refreshRateHz: 60
  };
  if (typeof document === 'undefined') return fallback;

  try {
    const canvas = document.createElement('canvas');
    canvas.width = 2;
    canvas.height = 2;
    const gl2 = canvas.getContext('webgl2', {
      alpha: true,
      antialias: false,
      depth: false,
      stencil: false,
      powerPreference: 'high-performance',
      failIfMajorPerformanceCaveat: false
    });
    const gl =
      gl2 ||
      canvas.getContext('webgl', {
        alpha: true,
        antialias: false,
        depth: false,
        stencil: false,
        powerPreference: 'high-performance'
      });

    if (!gl) {
      cachedCaps = fallback;
      return cachedCaps;
    }

    let renderer = String(gl.getParameter(gl.RENDERER) || 'WebGL');
    let vendor = String(gl.getParameter(gl.VENDOR) || 'Unknown');
    const dbg = gl.getExtension('WEBGL_debug_renderer_info');
    if (dbg) {
      renderer = String(gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) || renderer);
      vendor = String(gl.getParameter(dbg.UNMASKED_VENDOR_WEBGL) || vendor);
    }
    const maxTextureSize = Number(gl.getParameter(gl.MAX_TEXTURE_SIZE) || 0);
    const isSoftware = SOFTWARE_RENDERER_RE.test(renderer) || SOFTWARE_RENDERER_RE.test(vendor);

    // Explicitly release probe context immediately so we never leak a WebGL context slot
    gl.getExtension('WEBGL_lose_context')?.loseContext();

    cachedCaps = {
      webgl2: Boolean(gl2),
      webgl1: true,
      hardwareAccelerated: !isSoftware,
      renderer,
      vendor,
      maxTextureSize,
      refreshRateHz: 60
    };
    return cachedCaps;
  } catch {
    cachedCaps = fallback;
    return cachedCaps;
  }
}

export function applyGraphicsCapsToDocument(caps: GraphicsCapabilities): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  root.dataset.gpuAccelerated = caps.hardwareAccelerated ? 'true' : 'false';
  root.dataset.gpuRenderer = caps.renderer;
  root.dataset.webgl2 = caps.webgl2 ? 'true' : 'false';
}

const VERT_SRC = `#version 300 es
precision mediump float;
const vec2 POS[3] = vec2[3](vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
out vec2 v_uv;
void main() {
  vec2 p = POS[gl_VertexID];
  v_uv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}`;

const FRAG_SRC = `#version 300 es
precision mediump float;
in vec2 v_uv;
uniform float u_time;
uniform vec2 u_res;
uniform vec3 u_colA;
uniform vec3 u_colB;
uniform vec3 u_accent;
uniform int u_mode;
out vec4 fragColor;

float hash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
}
float noise(vec2 p) {
  vec2 i = floor(p);
  vec2 f = fract(p);
  vec2 u = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
             mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}

void main() {
  vec2 uv = v_uv;
  float t = u_time;
  vec3 col = vec3(0.0);
  float alpha = 0.0;

  if (u_mode == 0) {
    // Aurora ribbons
    float w1 = sin(uv.x * 3.2 + t * 0.7) * 0.18 + 0.35;
    float w2 = cos(uv.x * 2.5 - t * 0.55) * 0.20 + 0.65;
    float g1 = exp(-pow((uv.y - w1) * 3.1, 2.0));
    float g2 = exp(-pow((uv.y - w2) * 3.1, 2.0));
    col = u_colA * g1 + u_colB * g2;
    alpha = clamp((g1 + g2) * 0.52, 0.0, 0.85);
  } else if (u_mode == 1) {
    // Liquid glass organic blobs
    vec2 p1 = vec2(0.28 + sin(t * 0.5) * 0.08, 0.35 + cos(t * 0.4) * 0.08);
    vec2 p2 = vec2(0.72 + cos(t * 0.45) * 0.08, 0.65 + sin(t * 0.55) * 0.08);
    vec2 p3 = vec2(0.52 + sin(t * 0.35) * 0.09, 0.24 + cos(t * 0.6) * 0.07);
    float b1 = smoothstep(0.58, 0.02, length(uv - p1));
    float b2 = smoothstep(0.60, 0.02, length(uv - p2));
    float b3 = smoothstep(0.45, 0.02, length(uv - p3));
    col = u_colA * b1 + u_colB * b2 + u_accent * b3 * 0.75;
    alpha = clamp((b1 + b2 + b3) * 0.46, 0.0, 0.88);
  } else {
    // Cosmic Nebula fBm
    float n1 = noise(uv * 3.2 + vec2(t * 0.12, -t * 0.08));
    float n2 = noise(uv * 6.4 - vec2(t * 0.09, t * 0.11));
    float neb = clamp(n1 * 0.65 + n2 * 0.35, 0.0, 1.0);
    col = mix(u_colA, u_colB, neb) * 0.85 + u_accent * smoothstep(0.55, 0.95, neb) * 0.55;
    alpha = smoothstep(0.18, 0.88, neb) * 0.72;
  }
  fragColor = vec4(col, alpha);
}`;

export interface WebGLBackgroundHandle {
  render: (timeSec: number) => void;
  resize: (w: number, h: number) => void;
  dispose: () => void;
}

export function hexToVec3(hex: string): [number, number, number] {
  const c = hex.replace('#', '');
  if (c.length !== 6) return [0.49, 0.23, 0.93];
  return [
    (parseInt(c.slice(0, 2), 16) || 0) / 255,
    (parseInt(c.slice(2, 4), 16) || 0) / 255,
    (parseInt(c.slice(4, 6), 16) || 0) / 255
  ];
}

/**
 * Create an optional GPU-accelerated WebGL2 background shader handle.
 * Returns null if WebGL2 or hardware acceleration is unavailable so caller seamlessly falls back.
 */
export function createWebGLBackground(
  canvas: HTMLCanvasElement,
  mode: 'aurora' | 'liquid' | 'nebula',
  colA: string,
  colB: string,
  accent: string,
  onContextLost?: () => void
): WebGLBackgroundHandle | null {
  const caps = detectGraphicsCapabilities();
  if (!caps.webgl2 || !caps.hardwareAccelerated) return null;

  const gl = canvas.getContext('webgl2', {
    alpha: true,
    antialias: false,
    depth: false,
    stencil: false,
    premultipliedAlpha: false,
    powerPreference: 'high-performance'
  });
  if (!gl) return null;

  const compile = (type: number, src: string) => {
    const sh = gl.createShader(type);
    if (!sh) return null;
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
      gl.deleteShader(sh);
      return null;
    }
    return sh;
  };

  const vs = compile(gl.VERTEX_SHADER, VERT_SRC);
  const fs = compile(gl.FRAGMENT_SHADER, FRAG_SRC);
  if (!vs || !fs) {
    if (vs) gl.deleteShader(vs);
    if (fs) gl.deleteShader(fs);
    return null;
  }

  const prog = gl.createProgram();
  if (!prog) return null;
  gl.attachShader(prog, vs);
  gl.attachShader(prog, fs);
  gl.linkProgram(prog);
  gl.deleteShader(vs);
  gl.deleteShader(fs);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
    gl.deleteProgram(prog);
    return null;
  }

  const uTime = gl.getUniformLocation(prog, 'u_time');
  const uRes = gl.getUniformLocation(prog, 'u_res');
  const uColA = gl.getUniformLocation(prog, 'u_colA');
  const uColB = gl.getUniformLocation(prog, 'u_colB');
  const uAccent = gl.getUniformLocation(prog, 'u_accent');
  const uMode = gl.getUniformLocation(prog, 'u_mode');

  const modeInt = mode === 'aurora' ? 0 : mode === 'liquid' ? 1 : 2;
  const vA = hexToVec3(colA);
  const vB = hexToVec3(colB);
  const vAcc = hexToVec3(accent);
  let lost = false;

  const handleLost = (e: Event) => {
    e.preventDefault();
    lost = true;
    onContextLost?.();
  };
  canvas.addEventListener('webglcontextlost', handleLost);

  return {
    resize(w: number, h: number) {
      if (lost) return;
      canvas.width = Math.max(1, w);
      canvas.height = Math.max(1, h);
      gl.viewport(0, 0, canvas.width, canvas.height);
    },
    render(timeSec: number) {
      if (lost) return;
      gl.useProgram(prog);
      gl.uniform1f(uTime, timeSec);
      gl.uniform2f(uRes, canvas.width, canvas.height);
      gl.uniform3f(uColA, vA[0], vA[1], vA[2]);
      gl.uniform3f(uColB, vB[0], vB[1], vB[2]);
      gl.uniform3f(uAccent, vAcc[0], vAcc[1], vAcc[2]);
      gl.uniform1i(uMode, modeInt);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
    dispose() {
      canvas.removeEventListener('webglcontextlost', handleLost);
      if (!lost) {
        gl.deleteProgram(prog);
        gl.getExtension('WEBGL_lose_context')?.loseContext();
      }
    }
  };
}
