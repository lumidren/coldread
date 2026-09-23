// The engine as meshes. Every part the view can draw is built here from boxes, cylinders and
// swept tubes: no model files. The ECU does not know the shape of the block, only how many
// cylinders fire and in what order, so they stand in a row in firing order.

import { MeshBuilder, Xf, at, smoothPath } from './geometry.js';

const DEG = Math.PI / 180;

// Engine proportions in scene units. The ECU has no idea of real sizes or of the block's
// shape, so every engine is drawn at one nominal scale with its cylinders in a row.
const SPACING = 0.92;
const BORE = 0.36;
export const THROW = 0.3;
export const ROD = 1.02;
export const DECK = 1.6;
const CASE_TOP = 0.5;
const CASE_BOTTOM = -0.6;
const CASE_HALF = 0.56;
const WHEEL_R = 0.44;
const TOOTH = 0.07;
const SENSOR_ANGLE = Math.PI / 2;
const PLENUM_Y = 1.22;
const PLENUM_Z = -1.36; // the intake sits behind the block, so the cutaway faces the viewer
const GROUND_Y = -0.86;
const NOMINAL = 4;
export const MAX_CYL = 12;

// Surface colours, linear light.
const C = {
  steel: [0.36, 0.38, 0.41],
  alloy: [0.58, 0.56, 0.52],
  iron: [0.13, 0.14, 0.16],
  dark: [0.055, 0.06, 0.07],
  rubber: [0.03, 0.03, 0.035],
  amber: [0.8, 0.33, 0.04],
};

const alongX = (x, y, z) => at(x, y, z).rotateZ(-Math.PI / 2);


/** Where things sit for an engine of n cylinders. Before n is known, accessories sit where a four would put them. */
export function layout(n) {
  const m = n > 0 ? n : NOMINAL;
  const half = ((m - 1) * SPACING) / 2;
  const xs = [];
  for (let i = 0; i < n; i += 1) xs.push((i - (n - 1) / 2) * SPACING);
  return {
    xs,
    x0: -half,
    x1: half,
    wheel: [-half - 0.8, 0, 0],
    cam: [-half - 0.66, 1.94, 0.1],
    throttle: [-half - 0.65, PLENUM_Y, PLENUM_Z],
    wideband: [half, 0, 0],
    pump: [half + 1.3, -0.36, 1.0],
  };
}

// ---- the parts, as meshes ----

export function buildWheel(known, slots, missing) {
  const b = new MeshBuilder().color(C.steel);
  b.cylinder(alongX(-0.03, 0, 0), WHEEL_R, WHEEL_R, 0.06, 72);
  b.color(C.iron).cylinder(alongX(-0.08, 0, 0), 0.13, 0.13, 0.16, 24);
  if (known && slots > 0) {
    b.color(C.alloy);
    const pitch = (Math.PI * 2) / slots;
    const width = Math.max(0.005, (Math.PI * (WHEEL_R + TOOTH / 2)) / slots);
    for (let j = 0; j < slots - missing; j += 1) {
      b.box(new Xf().rotateX(SENSOR_ANGLE - j * pitch).translate(0, WHEEL_R + TOOTH / 2 - 0.004, 0), 0.06, TOOTH, width);
    }
  }
  return b.finish();
}

export function buildCrankSensor() {
  const b = new MeshBuilder();
  const reach = WHEEL_R + TOOTH;
  b.color(C.dark).cylinder(at(0, 0, reach + 0.025).rotateX(Math.PI / 2), 0.045, 0.045, 0.22, 14);
  b.color(C.iron).box(at(0, 0, reach + 0.15), 0.05, 0.2, 0.06);
  b.color(C.amber).box(at(0, 0, reach + 0.28), 0.08, 0.08, 0.07);
  return b.finish();
}

export function buildCrank(lay, n, tdc) {
  const b = new MeshBuilder().color(C.steel);
  const nose = lay.wheel[0];
  if (n === 0) {
    b.cylinder(alongX(nose, 0, 0), 0.085, 0.085, 1.5, 20);
    return b.finish();
  }
  const cheek = 0.115, web = 0.035;
  b.cylinder(alongX(nose, 0, 0), 0.085, 0.085, lay.xs[0] - cheek - web - nose, 20);
  for (let i = 0; i < n; i += 1) {
    const x = lay.xs[i];
    const a = -tdc[i] * DEG;
    for (const side of [-1, 1]) {
      const arm = new Xf().translate(x + side * cheek, 0, 0).rotateX(a);
      b.color(C.steel).box(arm.clone().translate(0, THROW / 2, 0), web * 2, THROW + 0.22, 0.22);
      b.cylinder(arm.clone().translate(-web, -0.13, 0).rotateZ(-Math.PI / 2), 0.29, 0.29, web * 2, 28);
    }
    b.color(C.alloy).cylinder(new Xf().translate(x - cheek, 0, 0).rotateX(a).translate(0, THROW, 0).rotateZ(-Math.PI / 2), 0.085, 0.085, cheek * 2, 18, false, false);
    const from = x + cheek + web;
    const to = i < n - 1 ? lay.xs[i + 1] - cheek - web : x + 0.48;
    b.color(C.steel).cylinder(alongX(from, 0, 0), 0.1, 0.1, to - from, 20);
  }
  b.cylinder(alongX(lay.xs[n - 1] + 0.48, 0, 0), 0.22, 0.22, 0.05, 28);
  return b.finish();
}

/** The crankcase as an open tray. Drawn as a shell, so only its far walls show. */
export function buildCase(lay) {
  const b = new MeshBuilder().color(C.iron);
  const len = lay.x1 - lay.x0 + 1.0;
  const height = CASE_TOP - CASE_BOTTOM;
  const midY = (CASE_TOP + CASE_BOTTOM) / 2;
  b.plate(at(0, CASE_BOTTOM, 0).rotateX(Math.PI), len, CASE_HALF * 2);
  b.plate(at(0, midY, CASE_HALF).rotateX(Math.PI / 2), len, height);
  b.plate(at(0, midY, -CASE_HALF).rotateX(-Math.PI / 2), len, height);
  b.plate(at(len / 2, midY, 0).rotateZ(-Math.PI / 2), height, CASE_HALF * 2);
  b.plate(at(-len / 2, midY, 0).rotateZ(Math.PI / 2), height, CASE_HALF * 2);
  return b.finish();
}

/** The solid bits of the block: deck rails, bore flanges, the bridge that carries each plug, bearing saddles. */
export function buildFrame(lay, n) {
  const b = new MeshBuilder().color(C.iron);
  const len = lay.x1 - lay.x0;
  for (const side of [-1, 1]) b.box(at(0, DECK - 0.01, side * (BORE + 0.14)), len + 2 * (BORE + 0.12), 0.05, 0.06);
  for (let i = 0; i < n; i += 1) {
    const x = lay.xs[i];
    b.ring(at(x, DECK - 0.04, 0), BORE + 0.015, BORE + 0.1, 0.06, 40);
    b.ring(at(x, CASE_TOP, 0), BORE + 0.015, BORE + 0.09, 0.04, 40);
    b.box(at(x, DECK + 0.05, 0), 0.15, 0.06, 2 * (BORE + 0.1));
  }
  for (let k = 0; k <= n; k += 1) {
    b.box(at(lay.x0 - SPACING / 2 + k * SPACING, CASE_BOTTOM / 2, 0), 0.05, -CASE_BOTTOM, CASE_HALF * 2 - 0.04);
  }
  return b.finish();
}

export function buildLiner() {
  return new MeshBuilder().color(C.iron).cylinder(at(0, CASE_TOP, 0), BORE + 0.02, BORE + 0.02, DECK - CASE_TOP, 44, false, false).finish();
}

/** Origin at the gudgeon pin. */
export function buildPiston() {
  const b = new MeshBuilder();
  const r = BORE - 0.012;
  b.color(C.alloy).cylinder(at(0, -0.17, 0), r, r, 0.29, 40, true, false);
  b.color(C.dark).cylinder(at(0, 0.12, 0), r - 0.02, r - 0.02, 0.018, 40, false, false);
  b.color(C.alloy).cylinder(at(0, 0.138, 0), r, r, 0.04, 40, false, false);
  b.color(C.dark).cylinder(at(0, 0.178, 0), r - 0.02, r - 0.02, 0.018, 40, false, false);
  b.color(C.alloy).cylinder(at(0, 0.196, 0), r, r, 0.044, 40, false, true);
  return b.finish();
}

/** Origin at the big end, small end at +ROD. */
export function buildRod() {
  const b = new MeshBuilder().color(C.steel);
  b.cylinder(alongX(-0.065, 0, 0), 0.15, 0.15, 0.13, 26);
  b.box(at(0, ROD / 2, 0), 0.06, ROD - 0.2, 0.12);
  b.cylinder(alongX(-0.055, ROD, 0), 0.08, 0.08, 0.11, 20);
  return b.finish();
}

export function buildCoil() {
  const b = new MeshBuilder();
  b.color(C.steel).cylinder(at(0, DECK - 0.03, 0), 0.03, 0.045, 0.11, 14);
  b.color(C.alloy).cylinder(at(0, DECK + 0.08, 0), 0.06, 0.06, 0.1, 6);
  b.color(C.rubber).cylinder(at(0, DECK + 0.18, 0), 0.07, 0.085, 0.3, 18);
  b.color(C.dark).box(at(0, DECK + 0.58, 0.02), 0.2, 0.2, 0.3);
  b.color(C.amber).box(at(0, DECK + 0.6, 0.21), 0.11, 0.09, 0.09);
  return b.finish();
}

export function buildInjector() {
  const b = new MeshBuilder();
  const base = at(0, 1.7, -0.6).rotateX(-35 * DEG);
  b.color(C.steel).cylinder(base, 0.026, 0.03, 0.1, 12);
  b.color(C.dark).cylinder(base.clone().translate(0, 0.1, 0), 0.055, 0.055, 0.2, 16);
  b.color(C.alloy).cylinder(base.clone().translate(0, 0.3, 0), 0.04, 0.04, 0.07, 14);
  b.color(C.amber).box(base.clone().translate(0, 0.22, -0.075), 0.08, 0.1, 0.07);
  return b.finish();
}

export function buildManifold(lay) {
  const b = new MeshBuilder().color(C.iron);
  b.tube([[lay.x0 - 0.42, PLENUM_Y, PLENUM_Z], [lay.x1 + 0.42, PLENUM_Y, PLENUM_Z]], 0.2, 26, false, true);
  for (const x of lay.xs) {
    b.tube(smoothPath([[x, PLENUM_Y + 0.1, PLENUM_Z + 0.06], [x, 1.66, -1.02], [x, 1.74, -0.72], [x, 1.63, -0.44]], 7), 0.105, 14, false, true);
  }
  const sensorX = lay.x1 + 0.1;
  b.color(C.dark).box(at(sensorX, PLENUM_Y + 0.24, PLENUM_Z), 0.16, 0.1, 0.12);
  b.color(C.amber).box(at(sensorX, PLENUM_Y + 0.25, PLENUM_Z - 0.09), 0.09, 0.07, 0.06);
  return b.finish();
}

/** Origin at the centre of the throttle bore. The bore is a shell so the plate shows. */
export function buildThrottleBore() {
  return new MeshBuilder().color(C.alloy).cylinder(alongX(-0.21, 0, 0), 0.19, 0.19, 0.42, 30, false, false).finish();
}

export function buildThrottleBody() {
  const b = new MeshBuilder().color(C.alloy);
  b.ring(alongX(-0.23, 0, 0), 0.19, 0.24, 0.04, 30);
  b.ring(alongX(0.19, 0, 0), 0.19, 0.24, 0.04, 30);
  b.color(C.steel).cylinder(at(0, 0, -0.27).rotateX(Math.PI / 2), 0.016, 0.016, 0.54, 10);
  b.color(C.dark).box(at(0, -0.34, 0.02), 0.28, 0.22, 0.24);
  b.color(C.amber).box(at(0, -0.36, 0.17), 0.12, 0.09, 0.08);
  return b.finish();
}

export function buildThrottlePlate() {
  return new MeshBuilder().color(C.alloy).cylinder(new Xf().rotateZ(-Math.PI / 2).translate(0, -0.006, 0), 0.172, 0.172, 0.012, 30).finish();
}

/** Origin at the centre of the target the cam sensor reads. */
export function buildCamTarget() {
  const b = new MeshBuilder().color(C.steel);
  b.cylinder(alongX(-0.02, 0, 0), 0.15, 0.15, 0.04, 28);
  b.cylinder(alongX(-0.05, 0, 0), 0.045, 0.045, 0.1, 14);
  b.color(C.alloy).box(at(0, 0.165, 0), 0.04, 0.05, 0.16);
  return b.finish();
}

export function buildCamSensor() {
  const b = new MeshBuilder();
  b.color(C.dark).cylinder(at(0, 0.235, 0), 0.045, 0.045, 0.2, 14);
  b.color(C.iron).box(at(0, 0.34, -0.09), 0.05, 0.05, 0.14);
  b.color(C.amber).box(at(0, 0.47, 0), 0.09, 0.07, 0.09);
  return b.finish();
}

/** A short piece of exhaust off the end of the head, with the wideband sensor in it. Origin on the crank line under the last cylinder. */
export function buildWideband() {
  const b = new MeshBuilder().color(C.iron);
  b.tube(smoothPath([[0.46, 1.5, 0.15], [0.86, 1.5, 0.15], [1.1, 1.26, 0.15], [1.16, 0.72, 0.15], [1.16, 0.4, 0.15]], 7), 0.125, 18, true, true);
  b.ring(alongX(0.46, 1.5, 0.15), 0.125, 0.19, 0.04, 24);
  const s = at(1.0, 1.43, 0.15).rotateZ(-52 * DEG);
  b.color(C.alloy).cylinder(s, 0.05, 0.05, 0.1, 6);
  b.color(C.steel).cylinder(s.clone().translate(0, 0.1, 0), 0.04, 0.04, 0.16, 12);
  b.color(C.amber).cylinder(s.clone().translate(0, 0.26, 0), 0.03, 0.03, 0.08, 10);
  return b.finish();
}

export function buildPump() {
  const b = new MeshBuilder();
  b.color(C.dark).box(at(0, 0, 0), 0.4, 0.2, 0.28);
  b.color(C.iron).box(at(-0.1, 0.16, 0), 0.13, 0.12, 0.13).box(at(0.08, 0.16, 0), 0.13, 0.12, 0.13);
  b.color(C.amber).box(at(0, 0, 0.17), 0.14, 0.08, 0.06);
  b.color(C.steel).cylinder(alongX(-0.26, -0.01, -0.34), 0.115, 0.115, 0.52, 22);
  b.color(C.alloy).cylinder(alongX(0.26, -0.01, -0.34), 0.035, 0.035, 0.1, 10);
  return b.finish();
}

export function buildGrid() {
  const v = [];
  const reach = 7, step = 0.5;
  for (let k = -reach; k <= reach + 1e-6; k += step) {
    v.push(k, GROUND_Y, -reach, 0.46, 0.55, 0.66, 0.075, k, GROUND_Y, reach, 0.46, 0.55, 0.66, 0.075);
    v.push(-reach, GROUND_Y, k, 0.46, 0.55, 0.66, 0.075, reach, GROUND_Y, k, 0.46, 0.55, 0.66, 0.075);
  }
  return new Float32Array(v);
}
