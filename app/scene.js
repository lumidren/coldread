// The engine view. A WebGL2 scene, built from code, that draws what the ECU believes:
// fog where it is unsure, metal where it is sure. Nothing here invents a belief. update()
// is handed the server's state, and every part's solidity is the certainty found in it.

import { POINT_FLOATS, VERTEX_FLOATS, hazePoints, mat4, mulberry32, samplePoints } from './geometry.js';
import { fixed, ordinal, percent } from './format.js';
import {
  DECK, MAX_CYL, ROD, THROW,
  buildCamSensor, buildCamTarget, buildCase, buildCoil, buildCrank, buildCrankSensor, buildFrame, buildGrid,
  buildInjector, buildLiner, buildManifold, buildPiston, buildPump, buildRod, buildThrottleBody,
  buildThrottleBore, buildThrottlePlate, buildWheel, buildWideband, layout,
} from './parts.js';
import * as glsl from './shaders.js';

const DEG = Math.PI / 180;
const BG = [11 / 255, 13 / 255, 16 / 255];
const FOV = 32 * DEG;
const LOOK_Y = 1.33; // the view looks at a point above the crank, so the engine sits below the words

// How a part moves.
const STATIC = 0, CRANK = 1, PISTON = 2, CONROD = 3, PLATE = 4, CAM = 5;

// The crank is drawn slowed down: a screen cannot show 20 turns a second. This sets how
// hard the speed is compressed (turns per second shown = K * ln(1 + true / K)).
const SLOW_K = 0.6;

const clamp = (x, lo, hi) => Math.min(hi, Math.max(lo, x));
const smooth = (a, b, x) => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};

function hashString(s) {
  let h = 2166136261;
  for (let i = 0; i < s.length; i += 1) h = Math.imul(h ^ s.charCodeAt(i), 16777619);
  return h >>> 0;
}

// ---- the scene ----

function compile(gl, vs, fs, uniforms) {
  const prog = gl.createProgram();
  for (const [type, src] of [[gl.VERTEX_SHADER, vs], [gl.FRAGMENT_SHADER, fs]]) {
    const sh = gl.createShader(type);
    gl.shaderSource(sh, src);
    gl.compileShader(sh);
    if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh) || 'shader failed to compile');
    gl.attachShader(prog, sh);
    gl.deleteShader(sh);
  }
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog) || 'program failed to link');
  const u = {};
  for (const name of uniforms) u[name] = gl.getUniformLocation(prog, name);
  return { prog, u };
}

/**
 * Creates the engine view on `canvas`. Tags (small labels pinned to parts) go into `tagLayer`.
 * Returns null if WebGL2 is not available.
 */
export function createScene(canvas, tagLayer, { still = false } = {}) {
  const gl = canvas.getContext('webgl2', { antialias: true, alpha: false, powerPreference: 'high-performance' });
  if (!gl) return null;

  const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
  let prog = null;
  let grid = null;
  let haze = null;

  const parts = [];
  const byKey = new Map();
  const view = mat4.create(), proj = mat4.create(), viewProj = mat4.create();
  const cam = { yaw: -0.62, pitch: 0.3, zoom: 1, dist: 9, wantDist: 9, x: 0, wantX: 0, hold: 0, dragging: false, px: 0, py: 0, eye: [0, 0, 0] };
  const size = { w: 1, h: 1, cssW: 1, cssH: 1, aspect: 1.6, pixels: 500, pending: true };

  // What the ECU believes, copied out of the last state so the frame loop reads plain numbers.
  const eng = {
    hidden: false,
    n: 0,
    geomN: 0,
    cylSig: '0',
    wheelSig: '',
    tdc: new Float32Array(MAX_CYL),
    coilPulled: new Uint8Array(MAX_CYL),
    flash: new Float32Array(MAX_CYL),
    angle: 0,
    apiAngle: -1,
    angleKnown: false,
    rpm: 0,
    speed: 1,
    sparks: false,
    throttle: 0,
    throttleShown: 0,
    slow: 1,
    lay: layout(0),
    source: null,
  };
  let hazeShown = 0.85;
  let time = 0;
  let last = 0;
  let raf = 0;
  let highlight = null;

  // ---- GPU resources ----

  function uploadMesh(mesh) {
    const vao = gl.createVertexArray();
    const vbo = gl.createBuffer();
    const ibo = gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, mesh.data, gl.STATIC_DRAW);
    const stride = VERTEX_FLOATS * 4;
    for (let k = 0; k < 3; k += 1) {
      gl.enableVertexAttribArray(k);
      gl.vertexAttribPointer(k, 3, gl.FLOAT, false, stride, k * 12);
    }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    return { vao, buffers: [vbo, ibo], count: mesh.indices.length };
  }

  function uploadCloud(cloud) {
    const vao = gl.createVertexArray();
    const vbo = gl.createBuffer();
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, cloud.data, gl.STATIC_DRAW);
    const stride = POINT_FLOATS * 4;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, stride, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, stride, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 4, gl.FLOAT, false, stride, 24);
    gl.bindVertexArray(null);
    return { vao, buffers: [vbo], count: cloud.count };
  }

  function release(res) {
    if (!res) return;
    gl.deleteVertexArray(res.vao);
    for (const b of res.buffers) gl.deleteBuffer(b);
  }

  function removePart(key) {
    const p = byKey.get(key);
    if (!p) return;
    release(p.mesh);
    release(p.cloud);
    byKey.delete(key);
    parts.splice(parts.indexOf(p), 1);
  }

  /**
   * Adds or replaces a part. `source` names the certainty that feeds it. A replaced part keeps
   * the solidity it had, so re-shaping a part does not send it back to fog.
   */
  function setPart(key, mesh, spec) {
    const prev = byKey.get(key);
    const extent = Math.max(mesh.max[0] - mesh.min[0], mesh.max[1] - mesh.min[1], mesh.max[2] - mesh.min[2]);
    const rand = mulberry32(hashString(key));
    const probe = samplePoints(mesh, 1, rand);
    const cloud = samplePoints(mesh, clamp(Math.round(probe.area * 300), 320, 4200), rand);
    const home = spec.home || [0, 0, 0];
    const part = {
      key,
      source: spec.source,
      index: spec.index ?? -1,
      wire: spec.wire || null,
      shell: spec.shell ? 1 : 0,
      motion: spec.motion || STATIC,
      lag: spec.lag || 0,
      sweep: spec.sweep || [0, 1, 0],
      home,
      pos: prev ? prev.pos : Float32Array.from(home),
      model: mat4.create(),
      min: mesh.min,
      inv: [0, 1, 2].map((k) => 1 / Math.max(1e-4, mesh.max[k] - mesh.min[k])),
      noiseScale: clamp(5.5 / extent, 1.8, 9),
      spread: clamp(0.25 + extent * 0.12, 0.3, 0.6),
      seed: rand() * 40,
      target: prev ? prev.target : 0,
      shown: prev ? prev.shown : 0,
      wait: 0,
      rising: false,
      glow: prev ? prev.glow : 0,
      presence: prev ? prev.presence : 0,
      mesh: uploadMesh(mesh),
      cloud: uploadCloud(cloud),
    };
    if (prev) removePart(key);
    parts.push(part);
    byKey.set(key, part);
  }

  function initGL() {
    prog = {
      mesh: compile(gl, glsl.MESH_VS, glsl.MESH_FS, ['uModel', 'uViewProj', 'uBoundsMin', 'uBoundsInv', 'uSweep', 'uCam', 'uBg', 'uCertainty', 'uTime', 'uNoiseScale', 'uSeed', 'uShell', 'uFlash', 'uFlashPos', 'uHighlight', 'uFadeNear']),
      point: compile(gl, glsl.POINT_VS, glsl.POINT_FS, ['uModel', 'uViewProj', 'uCertainty', 'uTime', 'uPixels', 'uSpread', 'uGain', 'uPuff']),
      backdrop: compile(gl, glsl.BACKDROP_VS, glsl.BACKDROP_FS, ['uBg', 'uAspect']),
      line: compile(gl, glsl.LINE_VS, glsl.LINE_FS, ['uViewProj', 'uFadeRadius']),
      spark: compile(gl, glsl.SPARK_VS, glsl.SPARK_FS, ['uViewProj', 'uPos', 'uSize', 'uPixels', 'uIntensity']),
    };

    const gridData = buildGrid();
    const gridVao = gl.createVertexArray();
    const gridVbo = gl.createBuffer();
    gl.bindVertexArray(gridVao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gridVbo);
    gl.bufferData(gl.ARRAY_BUFFER, gridData, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 28, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 28, 12);
    gl.bindVertexArray(null);
    grid = { vao: gridVao, count: gridData.length / 7 };

    haze = uploadCloud(hazePoints(2600, 2.7, 1.3, 1.25, mulberry32(7)));
    haze.model = mat4.translation(mat4.create(), 0.1, 0.78, 0.2);
    haze.empty = gl.createVertexArray();

    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.disable(gl.CULL_FACE);
    gl.clearColor(BG[0], BG[1], BG[2], 1);
  }

  // ---- building the engine from beliefs ----

  /** Parts that exist whatever the engine is: only their place depends on the cylinder count. */
  function buildFixtures() {
    const lay = eng.lay;
    setPart('sensor', buildCrankSensor(), { source: 'crank', wire: 'crank', home: lay.wheel, lag: 0.15 });
    setPart('bore', buildThrottleBore(), { source: 'throttle', wire: 'throttle', home: lay.throttle, shell: true, sweep: [1, 0, 0] });
    setPart('body', buildThrottleBody(), { source: 'throttle', wire: 'throttle', home: lay.throttle, sweep: [1, 0, 0] });
    setPart('plate', buildThrottlePlate(), { source: 'throttle', wire: 'throttle', home: lay.throttle, motion: PLATE, lag: 0.25 });
    setPart('camTarget', buildCamTarget(), { source: 'cam', wire: 'cam', home: lay.cam, motion: CAM });
    setPart('camSensor', buildCamSensor(), { source: 'cam', wire: 'cam', home: lay.cam, lag: 0.15 });
    setPart('wideband', buildWideband(), { source: 'wideband', wire: 'wideband', home: lay.wideband });
    setPart('pump', buildPump(), { source: 'pump', wire: 'pump', home: lay.pump });
  }

  function buildWheelPart() {
    const w = eng.wheel;
    setPart('wheel', buildWheel(w.known, w.slots, w.missing), { source: 'crank', wire: 'crank', home: eng.lay.wheel, motion: CRANK });
  }

  /** Everything whose shape depends on the cylinder count or the firing angles. */
  function buildCylinders(n) {
    const lay = layout(n);
    eng.lay = lay;
    eng.geomN = n;
    for (const key of [...byKey.keys()]) {
      const i = Number(key.split(':')[1]);
      if (Number.isInteger(i) && i >= n) removePart(key);
    }
    setPart('crank', buildCrank(lay, n, eng.tdc), { source: 'crank', wire: 'crank', motion: CRANK, sweep: [1, 0, 0] });
    setPart('manifold', buildManifold(lay), { source: 'manifold', wire: 'manifold', sweep: [0.7, 0.3, 0] });
    if (n === 0) {
      removePart('case');
      removePart('frame');
    } else {
      setPart('case', buildCase(lay), { source: 'block', shell: true, sweep: [0.6, 0.4, 0] });
      setPart('frame', buildFrame(lay, n), { source: 'block', sweep: [0.5, 0.5, 0], lag: 0.2 });
    }
    for (let i = 0; i < n; i += 1) {
      const home = [lay.xs[i], 0, 0];
      const lag = 0.1 + i * 0.11;
      setPart(`liner:${i}`, buildLiner(), { source: 'block', index: i, home, shell: true, lag });
      setPart(`piston:${i}`, buildPiston(), { source: 'pistons', index: i, home, motion: PISTON, lag: lag + 0.1 });
      setPart(`rod:${i}`, buildRod(), { source: 'pistons', index: i, home, motion: CONROD, lag: lag + 0.05 });
      setPart(`coil:${i}`, buildCoil(), { source: 'coils', index: i, wire: `coil:${i}`, home, lag: i * 0.07 });
      setPart(`inj:${i}`, buildInjector(), { source: 'injectors', index: i, wire: `inj:${i}`, home, lag: i * 0.07 });
    }
    for (const key of ['wheel', 'sensor']) byKey.get(key).home = lay.wheel;
    for (const key of ['bore', 'body', 'plate']) byKey.get(key).home = lay.throttle;
    for (const key of ['camTarget', 'camSensor']) byKey.get(key).home = lay.cam;
    byKey.get('wideband').home = lay.wideband;
    byKey.get('pump').home = lay.pump;

    const halfLen = (lay.pump[0] + 0.35 - (lay.wheel[0] - 0.3)) / 2;
    cam.wantX = (lay.pump[0] + 0.35 + lay.wheel[0] - 0.3) / 2;
    cam.span = halfLen;
  }

  // ---- tags: small labels pinned to parts ----

  const tags = [];
  function makeTag(part, offset) {
    const el = document.createElement('div');
    el.className = 'tag';
    tagLayer.appendChild(el);
    const tag = { el, part, offset, text: '', opacity: -1, at: [0, 0, 0] };
    tags.push(tag);
    return tag;
  }
  const named = {
    wheel: makeTag('wheel', [-0.1, 0.72, 0]),
    throttle: makeTag('body', [0, 0.36, 0]),
    cam: makeTag('camSensor', [0, 0.64, 0]),
    wideband: makeTag('wideband', [1.95, 0.95, 0.15]),
    pump: makeTag('pump', [0, -0.34, 0.1]),
  };
  const cylTags = [];
  for (let i = 0; i < MAX_CYL; i += 1) {
    const tag = makeTag(`liner:${i}`, [0, DECK + 0.84, 0]);
    tag.el.classList.add('tag-cyl');
    cylTags.push(tag);
  }
  function setTag(tag, text) {
    if (tag.text === text) return;
    tag.text = text;
    tag.el.textContent = text;
  }

  // ---- beliefs in ----

  function certaintyOf(source, index) {
    const src = eng.source;
    if (!src) return 0;
    const cylGone = eng.n === 0;
    switch (source) {
      case 'crank': return src.crank;
      case 'block': return cylGone ? 0 : src.block;
      case 'pistons': return cylGone ? 0 : src.pistons[index] ?? 0;
      case 'coils': return cylGone ? 0 : src.coils[index] ?? 0;
      case 'injectors': return cylGone ? 0 : src.injectors[index] ?? 0;
      default: return src[source] ?? 0;
    }
  }

  /** Takes the server's state (or null before HIDE) and aims every part at its certainty. */
  function update(state) {
    const hidden = Boolean(state && state.hidden);
    eng.hidden = hidden;
    if (!hidden) {
      eng.source = null;
      eng.n = 0;
      eng.apiAngle = -1;
      eng.rpm = 0;
      eng.sparks = false;
      eng.throttle = 0;
      for (const tag of tags) setTag(tag, '');
    } else {
      const b = state.belief;
      const cyl = b.cylinders;
      const n = cyl.known ? Math.min(cyl.n, MAX_CYL) : 0;
      eng.source = b.parts;
      eng.n = n;
      eng.apiAngle = state.engine_angle;
      eng.rpm = state.live.rpm;
      eng.speed = state.speed;
      eng.sparks = state.phase === 'Starting' || state.phase === 'Running';
      eng.throttle = state.live.throttle;

      const wheelSig = `${b.wheel.known}|${b.wheel.slots}|${b.wheel.missing}`;
      if (wheelSig !== eng.wheelSig) {
        eng.wheelSig = wheelSig;
        eng.wheel = b.wheel;
        buildWheelPart();
      }
      if (n > 0) {
        const sig = `${n}|${cyl.tdc_deg.join(',')}`;
        if (sig !== eng.cylSig) {
          eng.cylSig = sig;
          for (let i = 0; i < n; i += 1) eng.tdc[i] = cyl.tdc_deg[i];
          buildCylinders(n);
        }
        eng.coilPulled.fill(0);
        for (const out of b.outputs) {
          if (out.class === 'Coil' && out.slot >= 0 && out.slot < MAX_CYL && out.pulled) eng.coilPulled[out.slot] = 1;
        }
      }

      setTag(named.wheel, b.wheel.known ? `trigger wheel ${b.wheel.slots}−${b.wheel.missing}` : '');
      setTag(named.throttle, `throttle ${percent(state.live.throttle, 1)}`);
      setTag(named.cam, 'cam');
      setTag(named.wideband, state.live.lambda_ok ? `wideband λ ${fixed(state.live.lambda, 2)}` : 'wideband');
      setTag(named.pump, 'pump relay');
      for (let i = 0; i < MAX_CYL; i += 1) setTag(cylTags[i], i < n ? ordinal(i + 1) : '');
    }
    for (const p of parts) p.target = certaintyOf(p.source, p.index);
  }

  function setHighlight(wire) {
    highlight = wire;
  }

  // ---- one frame ----

  function resize() {
    size.pending = false;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    size.w = Math.max(1, Math.round(size.cssW * dpr));
    size.h = Math.max(1, Math.round(size.cssH * dpr));
    if (canvas.width !== size.w || canvas.height !== size.h) {
      canvas.width = size.w;
      canvas.height = size.h;
    }
    size.aspect = size.w / size.h;
    size.pixels = size.h / (2 * Math.tan(FOV / 2));
  }

  function stepCamera(dt) {
    if (cam.hold > 0) cam.hold -= dt;
    else if (!cam.dragging && !still && !calm) cam.yaw += 0.055 * dt;
    const t = Math.tan(FOV / 2);
    const span = cam.span || 2.6;
    // The words sit over the top of the view, so the engine is framed in the lower two thirds.
    cam.wantDist = (Math.max(span / (t * size.aspect * 0.74), 1.6 / (t * 0.64)) + 0.3) * cam.zoom;
    const k = 1 - Math.exp(-dt / 0.45);
    cam.dist += (cam.wantDist - cam.dist) * k;
    cam.x += (cam.wantX - cam.x) * k;
    const cp = Math.cos(cam.pitch);
    cam.eye[0] = cam.x + cam.dist * Math.sin(cam.yaw) * cp;
    cam.eye[1] = LOOK_Y + cam.dist * Math.sin(cam.pitch);
    cam.eye[2] = 0.15 + cam.dist * Math.cos(cam.yaw) * cp;
    mat4.lookAt(view, cam.eye[0], cam.eye[1], cam.eye[2], cam.x, LOOK_Y, 0.15);
    mat4.perspective(proj, FOV, size.aspect, 0.5, 60);
    mat4.multiply(viewProj, proj, view);
  }

  /** Moves the drawn crank. See SLOW_K: above a slow turn the crank is shown slowed, and the caption says by how much. */
  function stepCrank(dt) {
    const known = eng.hidden && eng.apiAngle >= 0;
    if (known && !eng.angleKnown) eng.angle = eng.apiAngle;
    eng.angleKnown = known;
    const before = eng.angle;
    const turns = known ? (eng.rpm / 60) * eng.speed : 0;
    if (known && turns < 0.05) {
      // Stopped or paused: settle on exactly where the ECU says the crank is.
      const gap = ((eng.apiAngle - eng.angle + 1080) % 720) - 360;
      eng.angle = (eng.angle + gap * (1 - Math.exp(-dt / 0.12)) + 720) % 720;
      eng.slow = 1;
    } else if (known) {
      const shown = SLOW_K * Math.log(1 + turns / SLOW_K);
      eng.angle = (eng.angle + shown * 360 * dt) % 720;
      eng.slow = turns / shown;
    } else {
      eng.slow = 1;
    }
    const fade = Math.exp(-dt / 0.085);
    for (let i = 0; i < eng.geomN; i += 1) {
      eng.flash[i] *= fade;
      if (!eng.sparks || !known || eng.coilPulled[i] || eng.n === 0 || turns < 0.05) continue;
      const was = (before - eng.tdc[i] + 1440) % 720;
      const now = (eng.angle - eng.tdc[i] + 1440) % 720;
      if (now < was && was - now > 360) eng.flash[i] = 1;
    }
    eng.throttleShown += (eng.throttle - eng.throttleShown) * (1 - Math.exp(-dt / 0.08));
  }

  function stepParts(dt) {
    const theta = eng.angle * DEG;
    const rise = 1 - Math.exp(-dt / 0.85);
    const fall = 1 - Math.exp(-dt / 0.5);
    const glide = 1 - Math.exp(-dt / 0.5);
    const settle = 1 - Math.exp(-dt / 0.45);
    let cylPresent = 0;
    for (let k = 0; k < parts.length; k += 1) {
      const p = parts[k];
      if (p.target > p.shown + 0.2 && !p.rising) {
        p.rising = true;
        p.wait = p.lag;
      }
      if (p.wait > 0) p.wait -= dt;
      else p.shown += (p.target - p.shown) * (p.target > p.shown ? rise : fall);
      if (Math.abs(p.target - p.shown) < 0.02) p.rising = false;
      p.glow += ((highlight !== null && p.wire === highlight ? 1 : 0) - p.glow) * (1 - Math.exp(-dt / 0.12));
      p.presence += ((p.target >= 0.004 ? 1 : 0) - p.presence) * settle;
      if (p.index >= 0 || p.key === 'case' || p.key === 'frame') cylPresent = Math.max(cylPresent, p.presence);

      const pos = p.pos, home = p.home;
      pos[0] += (home[0] - pos[0]) * glide;
      pos[1] += (home[1] - pos[1]) * glide;
      pos[2] += (home[2] - pos[2]) * glide;
      const phi = p.index >= 0 ? theta - eng.tdc[p.index] * DEG : 0;
      switch (p.motion) {
        case CRANK:
          mat4.rotationX(p.model, theta, pos[0], pos[1], pos[2]);
          break;
        case PISTON: {
          const s = THROW * Math.sin(phi);
          mat4.translation(p.model, pos[0], THROW * Math.cos(phi) + Math.sqrt(ROD * ROD - s * s), 0);
          break;
        }
        case CONROD: {
          const s = THROW * Math.sin(phi);
          mat4.rotationX(p.model, Math.asin(-s / ROD), pos[0], THROW * Math.cos(phi), s);
          break;
        }
        case PLATE:
          mat4.rotationZ(p.model, clamp(eng.throttleShown, 0, 1) * 82 * DEG);
          p.model[12] = pos[0];
          p.model[13] = pos[1];
          p.model[14] = pos[2];
          break;
        case CAM:
          mat4.rotationX(p.model, theta / 2, pos[0], pos[1], pos[2]);
          break;
        default:
          mat4.translation(p.model, pos[0], pos[1], pos[2]);
      }
    }
    // The ECU has dropped its cylinder count (the engine stopped). The old cylinders turn
    // back to fog, the fog thins, and then they are taken away.
    if (eng.n === 0 && eng.geomN > 0 && cylPresent < 0.02) {
      eng.cylSig = '0';
      buildCylinders(0);
    }
    const block = byKey.get('case');
    const hazeWant = eng.hidden ? 1 - smooth(0.1, 0.7, block ? block.shown : 0) : 0.85;
    hazeShown += (hazeWant - hazeShown) * (1 - Math.exp(-dt / 0.8));
  }

  function draw() {
    gl.viewport(0, 0, size.w, size.h);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);

    gl.depthMask(false);
    gl.useProgram(prog.backdrop.prog);
    gl.uniform3fv(prog.backdrop.u.uBg, BG);
    gl.uniform1f(prog.backdrop.u.uAspect, size.aspect);
    gl.bindVertexArray(haze.empty);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.depthMask(true);

    let u = prog.mesh.u;
    gl.useProgram(prog.mesh.prog);
    gl.uniformMatrix4fv(u.uViewProj, false, viewProj);
    gl.uniform3fv(u.uCam, cam.eye);
    gl.uniform3fv(u.uBg, BG);
    gl.uniform1f(u.uTime, time);
    gl.uniform1f(u.uFadeNear, cam.dist - 1.5);
    for (let k = 0; k < parts.length; k += 1) {
      const p = parts[k];
      if (p.shown < 0.07) continue;
      gl.uniformMatrix4fv(u.uModel, false, p.model);
      gl.uniform3fv(u.uBoundsMin, p.min);
      gl.uniform3fv(u.uBoundsInv, p.inv);
      gl.uniform3fv(u.uSweep, p.sweep);
      gl.uniform1f(u.uCertainty, p.shown);
      gl.uniform1f(u.uNoiseScale, p.noiseScale);
      gl.uniform1f(u.uSeed, p.seed);
      gl.uniform1f(u.uShell, p.shell);
      gl.uniform1f(u.uHighlight, p.glow);
      const lit = p.index >= 0 && (p.source === 'block' || p.source === 'pistons');
      gl.uniform1f(u.uFlash, lit ? eng.flash[p.index] : 0);
      if (lit) gl.uniform3f(u.uFlashPos, p.pos[0], DECK - 0.04, 0);
      gl.bindVertexArray(p.mesh.vao);
      gl.drawElements(gl.TRIANGLES, p.mesh.count, gl.UNSIGNED_INT, 0);
    }

    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.depthMask(false);

    gl.useProgram(prog.line.prog);
    gl.uniformMatrix4fv(prog.line.u.uViewProj, false, viewProj);
    gl.uniform1f(prog.line.u.uFadeRadius, 7);
    gl.bindVertexArray(grid.vao);
    gl.drawArrays(gl.LINES, 0, grid.count);

    u = prog.point.u;
    gl.useProgram(prog.point.prog);
    gl.uniformMatrix4fv(u.uViewProj, false, viewProj);
    gl.uniform1f(u.uTime, time);
    gl.uniform1f(u.uPixels, size.pixels);
    if (hazeShown > 0.01) {
      gl.uniformMatrix4fv(u.uModel, false, haze.model);
      gl.uniform1f(u.uCertainty, 0.1);
      gl.uniform1f(u.uSpread, 0.3);
      gl.uniform1f(u.uGain, 0.17 * hazeShown);
      gl.uniform1f(u.uPuff, 0.62);
      gl.bindVertexArray(haze.vao);
      gl.drawArrays(gl.POINTS, 0, haze.count);
    }
    gl.uniform1f(u.uPuff, 0.2);
    for (let k = 0; k < parts.length; k += 1) {
      const p = parts[k];
      if (p.shown > 0.985 || p.presence < 0.01) continue;
      gl.uniformMatrix4fv(u.uModel, false, p.model);
      gl.uniform1f(u.uCertainty, p.shown);
      gl.uniform1f(u.uSpread, p.spread);
      gl.uniform1f(u.uGain, 0.7 * p.presence);
      gl.bindVertexArray(p.cloud.vao);
      // Fog needs fewer, larger points than the dust that clings to a nearly certain part.
      gl.drawArrays(gl.POINTS, 0, Math.ceil(p.cloud.count * (0.4 + 0.6 * p.shown)));
    }

    u = prog.spark.u;
    gl.useProgram(prog.spark.prog);
    gl.uniformMatrix4fv(u.uViewProj, false, viewProj);
    gl.uniform1f(u.uPixels, size.pixels);
    gl.uniform1f(u.uSize, 0.95);
    gl.bindVertexArray(haze.empty);
    for (let i = 0; i < eng.geomN; i += 1) {
      if (eng.flash[i] < 0.02) continue;
      gl.uniform3f(u.uPos, eng.lay.xs[i], DECK - 0.03, 0);
      gl.uniform1f(u.uIntensity, eng.flash[i]);
      gl.drawArrays(gl.POINTS, 0, 1);
    }
    gl.bindVertexArray(null);
  }

  function placeTags() {
    const m = viewProj;
    for (let k = 0; k < tags.length; k += 1) {
      const tag = tags[k];
      const p = byKey.get(tag.part);
      let opacity = 0;
      if (p && tag.text) {
        const x = p.pos[0] + tag.offset[0], y = p.pos[1] + tag.offset[1], z = p.pos[2] + tag.offset[2];
        const w = m[3] * x + m[7] * y + m[11] * z + m[15];
        if (w > 0.1) {
          const sx = ((m[0] * x + m[4] * y + m[8] * z + m[12]) / w) * 0.5 + 0.5;
          const sy = ((m[1] * x + m[5] * y + m[9] * z + m[13]) / w) * 0.5 + 0.5;
          tag.el.style.transform = `translate(${(sx * size.cssW).toFixed(1)}px, ${((1 - sy) * size.cssH).toFixed(1)}px) translate(-50%, -50%)`;
          opacity = smooth(0.4, 0.75, p.shown);
        }
      }
      const shown = Math.round(opacity * 20) / 20;
      if (shown !== tag.opacity) {
        tag.opacity = shown;
        tag.el.style.opacity = String(shown);
      }
    }
  }

  function frame(ms) {
    raf = requestAnimationFrame(frame);
    const now = ms / 1000;
    const dt = clamp(now - last, 0, 0.05);
    last = now;
    time += dt;
    if (size.pending) resize();
    if (size.cssW < 2 || size.cssH < 2) return;
    stepCamera(dt);
    stepCrank(dt);
    stepParts(dt);
    draw();
    placeTags();
  }

  // ---- input ----

  const nudge = () => {
    cam.hold = 6;
  };
  canvas.addEventListener('pointerdown', (e) => {
    cam.dragging = true;
    cam.px = e.clientX;
    cam.py = e.clientY;
    canvas.setPointerCapture(e.pointerId);
  });
  canvas.addEventListener('pointermove', (e) => {
    if (!cam.dragging) return;
    cam.yaw -= (e.clientX - cam.px) * 0.006;
    cam.pitch = clamp(cam.pitch + (e.clientY - cam.py) * 0.004, 0.03, 1.25);
    cam.px = e.clientX;
    cam.py = e.clientY;
    nudge();
  });
  const endDrag = () => {
    cam.dragging = false;
  };
  canvas.addEventListener('pointerup', endDrag);
  canvas.addEventListener('pointercancel', endDrag);
  canvas.addEventListener('wheel', (e) => {
    const zoom = clamp(cam.zoom * Math.exp(e.deltaY * 0.0012), 0.5, 1.7);
    if (zoom === cam.zoom) return; // at the end of the range the page scrolls as usual
    cam.zoom = zoom;
    e.preventDefault();
  }, { passive: false });
  canvas.addEventListener('keydown', (e) => {
    const step = { ArrowLeft: [0.12, 0, 1], ArrowRight: [-0.12, 0, 1], ArrowUp: [0, 0.08, 1], ArrowDown: [0, -0.08, 1], '+': [0, 0, 0.9], '=': [0, 0, 0.9], '-': [0, 0, 1.1] }[e.key];
    if (!step) return;
    cam.yaw += step[0];
    cam.pitch = clamp(cam.pitch + step[1], 0.03, 1.25);
    cam.zoom = clamp(cam.zoom * step[2], 0.5, 1.7);
    nudge();
    e.preventDefault();
  });

  const observer = new ResizeObserver((entries) => {
    const box = entries[0].contentRect;
    size.cssW = box.width;
    size.cssH = box.height;
    size.pending = true;
  });
  observer.observe(canvas);

  canvas.addEventListener('webglcontextlost', (e) => {
    e.preventDefault();
    cancelAnimationFrame(raf);
  });
  canvas.addEventListener('webglcontextrestored', () => {
    parts.length = 0;
    byKey.clear();
    start();
  });

  function start() {
    initGL();
    eng.wheel = eng.wheel || { known: false, slots: 0, missing: 0 };
    buildFixtures();
    buildWheelPart();
    buildCylinders(eng.geomN);
    raf = requestAnimationFrame(frame);
  }
  start();

  return {
    update,
    setHighlight,
    /** How the crank is being drawn right now, for the caption. */
    status() {
      return { angleKnown: eng.angleKnown, slow: eng.slow, cylinders: eng.geomN };
    },
  };
}
