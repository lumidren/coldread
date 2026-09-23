// GLSL for the engine view. One idea runs through all of it: a part is drawn twice, as a
// drifting cloud of points and as a lit surface, and a single number, certainty, decides
// how much of each you see. At 0 the points wander and no surface passes the dissolve test.
// As it rises the points settle onto the surface and the surface grows in through a noise field.

const NOISE = `
float hash13(vec3 p) {
  p = fract(p * 0.3183099 + 0.1);
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float vnoise(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(mix(hash13(i), hash13(i + vec3(1, 0, 0)), f.x), mix(hash13(i + vec3(0, 1, 0)), hash13(i + vec3(1, 1, 0)), f.x), f.y),
    mix(mix(hash13(i + vec3(0, 0, 1)), hash13(i + vec3(1, 0, 1)), f.x), mix(hash13(i + vec3(0, 1, 1)), hash13(i + vec3(1, 1, 1)), f.x), f.y),
    f.z);
}
float fbm(vec3 p) {
  return 0.5 * vnoise(p) + 0.3 * vnoise(p * 2.03 + 7.1) + 0.2 * vnoise(p * 4.1 + 13.7);
}
float hash12(vec2 p) {
  vec3 q = fract(vec3(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}
`;

export const MESH_VS = `#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNor;
layout(location = 2) in vec3 aCol;
uniform mat4 uModel;
uniform mat4 uViewProj;
uniform vec3 uBoundsMin;
uniform vec3 uBoundsInv;
uniform vec3 uSweep;
out vec3 vWorld;
out vec3 vNor;
out vec3 vLocal;
out vec3 vCol;
out float vSweep;
void main() {
  vec4 w = uModel * vec4(aPos, 1.0);
  vWorld = w.xyz;
  vNor = mat3(uModel) * aNor;
  vLocal = aPos;
  vCol = aCol;
  vSweep = dot((aPos - uBoundsMin) * uBoundsInv, uSweep);
  gl_Position = uViewProj * w;
}`;

export const MESH_FS = `#version 300 es
precision highp float;
in vec3 vWorld;
in vec3 vNor;
in vec3 vLocal;
in vec3 vCol;
in float vSweep;
uniform vec3 uCam;
uniform vec3 uBg;
uniform float uCertainty;
uniform float uTime;
uniform float uNoiseScale;
uniform float uSeed;
uniform float uShell;
uniform float uFlash;
uniform vec3 uFlashPos;
uniform float uHighlight;
uniform float uFadeNear;
out vec4 outColor;
${NOISE}
vec3 tone(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
  vec3 toCam = uCam - vWorld;
  float dist = length(toCam);
  vec3 V = toCam / dist;
  vec3 N = normalize(vNor);
  float facing = dot(N, V);
  // A shell is a cutaway: the wall nearest the eye is left out, so what is inside shows.
  if (uShell > 0.5 && facing > 0.0) discard;
  if (facing < 0.0) {
    N = -N;
    facing = -facing;
  }

  // Certainty to coverage. Below about 0.06 nothing is solid; by about 0.75 the part is whole.
  float cover = smoothstep(0.06, 0.74, uCertainty);
  float glow = 0.0;
  if (cover < 0.999) {
    vec3 q = vLocal * uNoiseScale + vec3(uSeed, uSeed * 1.7 + uTime * 0.035 * (1.0 - cover), uSeed * 0.3);
    float f = mix(fbm(q), vSweep, 0.32);
    float edge = mix(-0.06, 1.05, cover);
    if (f > edge) discard;
    glow = smoothstep(edge - 0.07, edge, f);
  }

  const vec3 amber = vec3(0.87, 0.35, 0.03);
  const vec3 rim = vec3(0.50, 0.44, 0.36);
  vec3 L1 = normalize(vec3(0.45, 0.82, 0.36));
  vec3 L2 = normalize(vec3(-0.7, 0.2, -0.65));
  float d1 = max(dot(N, L1), 0.0);
  float d2 = max(dot(N, L2), 0.0);
  float hemi = 0.5 + 0.5 * N.y;
  float spec = pow(max(dot(N, normalize(L1 + V)), 0.0), 42.0);
  float fres = pow(1.0 - clamp(facing, 0.0, 1.0), 3.0);

  vec3 col = vCol * (mix(vec3(0.030, 0.034, 0.042), vec3(0.15, 0.16, 0.18), hemi) + vec3(1.0, 0.96, 0.90) * d1 * 0.95);
  col += vec3(1.0, 0.95, 0.88) * spec * 0.30;
  col += rim * (d2 * 0.26 + fres * 0.16);
  if (uShell > 0.5) col *= 0.62;

  float fl = uFlash * exp(-distance(vWorld, uFlashPos) * 2.4);
  col += vec3(1.0, 0.70, 0.34) * fl * 2.6;
  col += amber * uHighlight * (0.22 + 0.5 * fres);
  col = mix(col, amber * 2.4, glow * 0.9);

  vec3 bgLin = pow(uBg, vec3(2.2));
  col = mix(col, bgLin, smoothstep(uFadeNear, uFadeNear + 11.0, dist) * 0.6);
  col = pow(tone(col), vec3(1.0 / 2.2));
  col += (hash12(gl_FragCoord.xy) - 0.5) / 255.0;
  outColor = vec4(col, 1.0);
}`;

export const POINT_VS = `#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNor;
layout(location = 2) in vec4 aSeed;
uniform mat4 uModel;
uniform mat4 uViewProj;
uniform float uCertainty;
uniform float uTime;
uniform float uPixels;
uniform float uSpread;
uniform float uGain;
uniform float uPuff;
out float vAlpha;
out vec3 vCol;
void main() {
  float u = 1.0 - uCertainty;
  float amp = mix(0.012, uSpread, pow(u, 1.7));
  vec3 ph = aSeed.xyz * 6.2831853;
  vec3 drift = vec3(
    sin(uTime * 0.31 + ph.x + aPos.y * 1.7),
    sin(uTime * 0.27 + ph.y + aPos.z * 1.9),
    sin(uTime * 0.23 + ph.z + aPos.x * 1.3));
  vec3 r = aSeed.xyz * 2.0 - 1.0;
  r *= abs(r);
  vec3 off = (r * 1.1 + drift * 0.42) * amp + aNor * amp * 0.3;
  vec4 w = uModel * vec4(aPos + off, 1.0);
  gl_Position = uViewProj * w;
  // Most points are soft puffs that make the body of the fog. The rest are fine motes.
  float puff = step(0.2, aSeed.w);
  float vary = 0.6 + 0.8 * fract(aSeed.w * 7.31);
  float size = mix(0.010, mix(0.034, uPuff, puff), pow(u, 1.5)) * vary;
  gl_PointSize = max(1.0, size * uPixels / gl_Position.w);
  float breathe = 0.8 + 0.2 * sin(uTime * 1.1 + ph.x * 3.0);
  vAlpha = uGain * mix(0.03, mix(1.0, 0.2, puff), pow(u, 0.9)) * breathe;
  vCol = mix(vec3(0.46, 0.55, 0.66), vec3(0.94, 0.63, 0.19), smoothstep(0.30, 0.92, uCertainty));
}`;

export const POINT_FS = `#version 300 es
precision highp float;
in float vAlpha;
in vec3 vCol;
out vec4 outColor;
void main() {
  vec2 d = gl_PointCoord * 2.0 - 1.0;
  float r2 = dot(d, d);
  if (r2 > 1.0) discard;
  float a = exp(-r2 * 2.8) * vAlpha;
  outColor = vec4(vCol * a, a);
}`;

export const BACKDROP_VS = `#version 300 es
out vec2 vUv;
void main() {
  vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
  vUv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.9999, 1.0);
}`;

export const BACKDROP_FS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform vec3 uBg;
uniform float uAspect;
out vec4 outColor;
${NOISE}
void main() {
  vec2 d = (vUv - vec2(0.5, 0.46)) * vec2(uAspect, 1.0);
  float pool = exp(-dot(d, d) * 3.4);
  vec3 col = uBg + vec3(0.020, 0.025, 0.032) * pool;
  col += (hash12(gl_FragCoord.xy) - 0.5) / 255.0;
  outColor = vec4(col, 1.0);
}`;

export const LINE_VS = `#version 300 es
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec4 aCol;
uniform mat4 uViewProj;
out vec4 vCol;
out vec3 vWorld;
void main() {
  vCol = aCol;
  vWorld = aPos;
  gl_Position = uViewProj * vec4(aPos, 1.0);
}`;

export const LINE_FS = `#version 300 es
precision highp float;
in vec4 vCol;
in vec3 vWorld;
uniform float uFadeRadius;
out vec4 outColor;
void main() {
  float a = vCol.a * (1.0 - smoothstep(uFadeRadius * 0.3, uFadeRadius, length(vWorld.xz)));
  outColor = vec4(vCol.rgb * a, a);
}`;

export const SPARK_VS = `#version 300 es
uniform mat4 uViewProj;
uniform vec3 uPos;
uniform float uSize;
uniform float uPixels;
void main() {
  gl_Position = uViewProj * vec4(uPos, 1.0);
  gl_PointSize = uSize * uPixels / gl_Position.w;
}`;

export const SPARK_FS = `#version 300 es
precision highp float;
uniform float uIntensity;
out vec4 outColor;
void main() {
  vec2 d = gl_PointCoord * 2.0 - 1.0;
  float r2 = dot(d, d);
  if (r2 > 1.0) discard;
  vec3 col = vec3(1.0, 0.88, 0.66) * exp(-r2 * 14.0) * 1.1 + vec3(0.94, 0.55, 0.16) * exp(-r2 * 3.2) * 0.42;
  col *= uIntensity * (1.0 - r2);
  outColor = vec4(col, 1.0);
}`;
