// Procedural geometry and the small amount of matrix maths the engine view needs.
// Everything here runs when a mesh is built, never once per frame, except the mat4 helpers,
// which write into arrays the caller owns.

/** A small seeded random generator, so the fog looks the same on every load. */
export function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Column-major 4x4 matrices in Float32Array(16). `o` is always the output. */
export const mat4 = {
  create() {
    const m = new Float32Array(16);
    m[0] = 1;
    m[5] = 1;
    m[10] = 1;
    m[15] = 1;
    return m;
  },
  identity(o) {
    o.fill(0);
    o[0] = 1;
    o[5] = 1;
    o[10] = 1;
    o[15] = 1;
    return o;
  },
  /** o = a * b. Safe when o is a or b. */
  multiply(o, a, b) {
    const a00 = a[0], a01 = a[1], a02 = a[2], a03 = a[3];
    const a10 = a[4], a11 = a[5], a12 = a[6], a13 = a[7];
    const a20 = a[8], a21 = a[9], a22 = a[10], a23 = a[11];
    const a30 = a[12], a31 = a[13], a32 = a[14], a33 = a[15];
    for (let c = 0; c < 16; c += 4) {
      const b0 = b[c], b1 = b[c + 1], b2 = b[c + 2], b3 = b[c + 3];
      o[c] = a00 * b0 + a10 * b1 + a20 * b2 + a30 * b3;
      o[c + 1] = a01 * b0 + a11 * b1 + a21 * b2 + a31 * b3;
      o[c + 2] = a02 * b0 + a12 * b1 + a22 * b2 + a32 * b3;
      o[c + 3] = a03 * b0 + a13 * b1 + a23 * b2 + a33 * b3;
    }
    return o;
  },
  translation(o, x, y, z) {
    mat4.identity(o);
    o[12] = x;
    o[13] = y;
    o[14] = z;
    return o;
  },
  /** A turn about the X axis, then a move to (x, y, z). */
  rotationX(o, rad, x = 0, y = 0, z = 0) {
    const c = Math.cos(rad), s = Math.sin(rad);
    mat4.identity(o);
    o[5] = c;
    o[6] = s;
    o[9] = -s;
    o[10] = c;
    o[12] = x;
    o[13] = y;
    o[14] = z;
    return o;
  },
  rotationZ(o, rad) {
    const c = Math.cos(rad), s = Math.sin(rad);
    mat4.identity(o);
    o[0] = c;
    o[1] = s;
    o[4] = -s;
    o[5] = c;
    return o;
  },
  perspective(o, fovy, aspect, near, far) {
    const f = 1 / Math.tan(fovy / 2);
    o.fill(0);
    o[0] = f / aspect;
    o[5] = f;
    o[10] = (far + near) / (near - far);
    o[11] = -1;
    o[14] = (2 * far * near) / (near - far);
    return o;
  },
  /** A camera at (ex, ey, ez) looking at (tx, ty, tz), Y up. */
  lookAt(o, ex, ey, ez, tx, ty, tz) {
    let zx = ex - tx, zy = ey - ty, zz = ez - tz;
    let l = Math.hypot(zx, zy, zz) || 1;
    zx /= l;
    zy /= l;
    zz /= l;
    let xx = zz, xy = 0, xz = -zx;
    l = Math.hypot(xx, xy, xz) || 1;
    xx /= l;
    xz /= l;
    const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
    o[0] = xx;
    o[1] = yx;
    o[2] = zx;
    o[3] = 0;
    o[4] = xy;
    o[5] = yy;
    o[6] = zy;
    o[7] = 0;
    o[8] = xz;
    o[9] = yz;
    o[10] = zz;
    o[11] = 0;
    o[12] = -(xx * ex + xy * ey + xz * ez);
    o[13] = -(yx * ex + yy * ey + yz * ez);
    o[14] = -(zx * ex + zy * ey + zz * ez);
    o[15] = 1;
    return o;
  },
};

const SCRATCH = mat4.create();
const IDENTITY = mat4.create();

/** A transform built step by step, for placing primitives while a mesh is made. */
export class Xf {
  constructor(m) {
    this.m = m ? Float32Array.from(m) : mat4.create();
  }
  clone() {
    return new Xf(this.m);
  }
  translate(x, y, z) {
    mat4.multiply(this.m, this.m, mat4.translation(SCRATCH, x, y, z));
    return this;
  }
  rotateX(rad) {
    mat4.multiply(this.m, this.m, mat4.rotationX(SCRATCH, rad));
    return this;
  }
  rotateZ(rad) {
    mat4.multiply(this.m, this.m, mat4.rotationZ(SCRATCH, rad));
    return this;
  }
}

/** Shorthand for a fresh transform at (x, y, z). */
export function at(x = 0, y = 0, z = 0) {
  return new Xf().translate(x, y, z);
}

export const VERTEX_FLOATS = 9; // position, normal, colour
export const POINT_FLOATS = 10; // position, normal, four random numbers

/** Collects triangles. Each vertex carries a position, a normal and a colour. */
export class MeshBuilder {
  constructor() {
    this.data = [];
    this.idx = [];
    this.count = 0;
    this.rgb = [0.5, 0.5, 0.5];
  }

  color(rgb) {
    this.rgb = rgb;
    return this;
  }

  vertex(m, x, y, z, nx, ny, nz) {
    const px = m[0] * x + m[4] * y + m[8] * z + m[12];
    const py = m[1] * x + m[5] * y + m[9] * z + m[13];
    const pz = m[2] * x + m[6] * y + m[10] * z + m[14];
    let tx = m[0] * nx + m[4] * ny + m[8] * nz;
    let ty = m[1] * nx + m[5] * ny + m[9] * nz;
    let tz = m[2] * nx + m[6] * ny + m[10] * nz;
    const l = Math.hypot(tx, ty, tz) || 1;
    tx /= l;
    ty /= l;
    tz /= l;
    this.data.push(px, py, pz, tx, ty, tz, this.rgb[0], this.rgb[1], this.rgb[2]);
    this.count += 1;
    return this.count - 1;
  }

  quad(a, b, c, d) {
    this.idx.push(a, b, c, a, c, d);
  }

  /** A box centred on the transform's origin. */
  box(xf, sx, sy, sz) {
    const m = xf.m;
    const hx = sx / 2, hy = sy / 2, hz = sz / 2;
    const faces = [
      [1, 0, 0, 0, 1, 0, 0, 0, 1],
      [-1, 0, 0, 0, 0, 1, 0, 1, 0],
      [0, 1, 0, 0, 0, 1, 1, 0, 0],
      [0, -1, 0, 1, 0, 0, 0, 0, 1],
      [0, 0, 1, 1, 0, 0, 0, 1, 0],
      [0, 0, -1, 0, 1, 0, 1, 0, 0],
    ];
    for (const [nx, ny, nz, ux, uy, uz, vx, vy, vz] of faces) {
      const cx = nx * hx, cy = ny * hy, cz = nz * hz;
      const ax = ux * hx, ay = uy * hy, az = uz * hz;
      const bx = vx * hx, by = vy * hy, bz = vz * hz;
      const p0 = this.vertex(m, cx - ax - bx, cy - ay - by, cz - az - bz, nx, ny, nz);
      const p1 = this.vertex(m, cx + ax - bx, cy + ay - by, cz + az - bz, nx, ny, nz);
      const p2 = this.vertex(m, cx + ax + bx, cy + ay + by, cz + az + bz, nx, ny, nz);
      const p3 = this.vertex(m, cx - ax + bx, cy - ay + by, cz - az + bz, nx, ny, nz);
      this.quad(p0, p1, p2, p3);
    }
    return this;
  }

  /** A flat rectangle in the local XZ plane, facing +Y. */
  plate(xf, sx, sz) {
    const m = xf.m;
    const hx = sx / 2, hz = sz / 2;
    const p0 = this.vertex(m, -hx, 0, -hz, 0, 1, 0);
    const p1 = this.vertex(m, -hx, 0, hz, 0, 1, 0);
    const p2 = this.vertex(m, hx, 0, hz, 0, 1, 0);
    const p3 = this.vertex(m, hx, 0, -hz, 0, 1, 0);
    this.quad(p0, p1, p2, p3);
    return this;
  }

  /** A cylinder or cone along +Y from 0 to h: radius r0 at the bottom, r1 at the top. */
  cylinder(xf, r0, r1, h, seg = 24, capBottom = true, capTop = true) {
    const m = xf.m;
    const slope = (r0 - r1) / h;
    const first = this.count;
    for (let i = 0; i <= seg; i += 1) {
      const a = (i / seg) * Math.PI * 2;
      const c = Math.cos(a), s = Math.sin(a);
      this.vertex(m, r0 * c, 0, r0 * s, c, slope, s);
      this.vertex(m, r1 * c, h, r1 * s, c, slope, s);
    }
    for (let i = 0; i < seg; i += 1) {
      const k = first + i * 2;
      this.quad(k, k + 1, k + 3, k + 2);
    }
    if (capBottom && r0 > 0) this.disc(xf, r0, 0, -1, seg);
    if (capTop && r1 > 0) this.disc(xf, r1, h, 1, seg);
    return this;
  }

  /** A flat disc at height y, facing up (dir 1) or down (dir -1). */
  disc(xf, r, y, dir, seg = 24) {
    const m = xf.m;
    const centre = this.vertex(m, 0, y, 0, 0, dir, 0);
    const first = this.count;
    for (let i = 0; i <= seg; i += 1) {
      const a = (i / seg) * Math.PI * 2;
      this.vertex(m, r * Math.cos(a), y, r * Math.sin(a), 0, dir, 0);
    }
    for (let i = 0; i < seg; i += 1) this.idx.push(centre, first + i, first + i + 1);
    return this;
  }

  /** A ring with a hole: outer wall, inner wall and two flat faces, along +Y from 0 to h. */
  ring(xf, rIn, rOut, h, seg = 32) {
    const m = xf.m;
    this.cylinder(xf, rOut, rOut, h, seg, false, false);
    const first = this.count;
    for (let i = 0; i <= seg; i += 1) {
      const a = (i / seg) * Math.PI * 2;
      const c = Math.cos(a), s = Math.sin(a);
      this.vertex(m, rIn * c, 0, rIn * s, -c, 0, -s);
      this.vertex(m, rIn * c, h, rIn * s, -c, 0, -s);
      this.vertex(m, rIn * c, h, rIn * s, 0, 1, 0);
      this.vertex(m, rOut * c, h, rOut * s, 0, 1, 0);
      this.vertex(m, rIn * c, 0, rIn * s, 0, -1, 0);
      this.vertex(m, rOut * c, 0, rOut * s, 0, -1, 0);
    }
    for (let i = 0; i < seg; i += 1) {
      const k = first + i * 6;
      this.quad(k, k + 1, k + 7, k + 6);
      this.quad(k + 2, k + 3, k + 9, k + 8);
      this.quad(k + 4, k + 5, k + 11, k + 10);
    }
    return this;
  }

  /** A round pipe swept along a list of [x, y, z] points. */
  tube(path, radius, seg = 14, capStart = true, capEnd = true) {
    const n = path.length;
    const m = IDENTITY;
    let nx = 0, ny = 1, nz = 0;
    const first = this.count;
    let tx0 = 0, ty0 = 0, tz0 = 0, tx1 = 0, ty1 = 0, tz1 = 0;
    for (let i = 0; i < n; i += 1) {
      const a = path[Math.max(0, i - 1)], b = path[Math.min(n - 1, i + 1)];
      let tx = b[0] - a[0], ty = b[1] - a[1], tz = b[2] - a[2];
      const tl = Math.hypot(tx, ty, tz) || 1;
      tx /= tl;
      ty /= tl;
      tz /= tl;
      if (i === 0 && Math.abs(ty) > 0.9) {
        nx = 1;
        ny = 0;
      }
      // Keep the frame's normal square to the path as it bends.
      const d = nx * tx + ny * ty + nz * tz;
      nx -= d * tx;
      ny -= d * ty;
      nz -= d * tz;
      const nl = Math.hypot(nx, ny, nz) || 1;
      nx /= nl;
      ny /= nl;
      nz /= nl;
      const bx = ty * nz - tz * ny, by = tz * nx - tx * nz, bz = tx * ny - ty * nx;
      for (let k = 0; k <= seg; k += 1) {
        const ang = (k / seg) * Math.PI * 2;
        const c = Math.cos(ang), s = Math.sin(ang);
        const ox = nx * c + bx * s, oy = ny * c + by * s, oz = nz * c + bz * s;
        this.vertex(m, path[i][0] + ox * radius, path[i][1] + oy * radius, path[i][2] + oz * radius, ox, oy, oz);
      }
      if (i === 0) {
        tx0 = tx;
        ty0 = ty;
        tz0 = tz;
      }
      tx1 = tx;
      ty1 = ty;
      tz1 = tz;
    }
    for (let i = 0; i < n - 1; i += 1) {
      for (let k = 0; k < seg; k += 1) {
        const p = first + i * (seg + 1) + k;
        this.quad(p, p + seg + 1, p + seg + 2, p + 1);
      }
    }
    const cap = (ring, p, tx, ty, tz) => {
      const centre = this.vertex(m, p[0], p[1], p[2], tx, ty, tz);
      const start = this.count;
      for (let k = 0; k <= seg; k += 1) {
        const o = (ring + k) * VERTEX_FLOATS;
        this.vertex(m, this.data[o], this.data[o + 1], this.data[o + 2], tx, ty, tz);
      }
      for (let k = 0; k < seg; k += 1) this.idx.push(centre, start + k, start + k + 1);
    };
    if (capStart) cap(first, path[0], -tx0, -ty0, -tz0);
    if (capEnd) cap(first + (n - 1) * (seg + 1), path[n - 1], tx1, ty1, tz1);
    return this;
  }

  finish() {
    const data = new Float32Array(this.data);
    const min = [Infinity, Infinity, Infinity];
    const max = [-Infinity, -Infinity, -Infinity];
    for (let i = 0; i < data.length; i += VERTEX_FLOATS) {
      for (let k = 0; k < 3; k += 1) {
        if (data[i + k] < min[k]) min[k] = data[i + k];
        if (data[i + k] > max[k]) max[k] = data[i + k];
      }
    }
    return { data, indices: new Uint32Array(this.idx), min, max };
  }
}

/** A smooth curve through the given points (Catmull-Rom), as a list of points for `tube`. */
export function smoothPath(points, steps = 8) {
  const out = [];
  const n = points.length;
  for (let i = 0; i < n - 1; i += 1) {
    const p0 = points[Math.max(0, i - 1)], p1 = points[i], p2 = points[i + 1], p3 = points[Math.min(n - 1, i + 2)];
    for (let s = 0; s < steps; s += 1) {
      const t = s / steps, t2 = t * t, t3 = t2 * t;
      const p = [0, 0, 0];
      for (let k = 0; k < 3; k += 1) {
        p[k] = 0.5 * (2 * p1[k] + (p2[k] - p0[k]) * t + (2 * p0[k] - 5 * p1[k] + 4 * p2[k] - p3[k]) * t2 + (3 * p1[k] - p0[k] - 3 * p2[k] + p3[k]) * t3);
      }
      out.push(p);
    }
  }
  out.push(points[n - 1].slice());
  return out;
}

/**
 * Random points spread evenly over a mesh's surface: the raw material of the fog.
 * Each point gets a position, the surface normal there and four random numbers.
 */
export function samplePoints(mesh, count, rand) {
  const { data, indices } = mesh;
  const tris = indices.length / 3;
  const cdf = new Float32Array(tris);
  let total = 0;
  for (let t = 0; t < tris; t += 1) {
    const a = indices[t * 3] * VERTEX_FLOATS, b = indices[t * 3 + 1] * VERTEX_FLOATS, c = indices[t * 3 + 2] * VERTEX_FLOATS;
    const ux = data[b] - data[a], uy = data[b + 1] - data[a + 1], uz = data[b + 2] - data[a + 2];
    const vx = data[c] - data[a], vy = data[c + 1] - data[a + 1], vz = data[c + 2] - data[a + 2];
    total += 0.5 * Math.hypot(uy * vz - uz * vy, uz * vx - ux * vz, ux * vy - uy * vx);
    cdf[t] = total;
  }
  const out = new Float32Array(count * POINT_FLOATS);
  for (let i = 0; i < count; i += 1) {
    const r = rand() * total;
    let lo = 0, hi = tris - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (cdf[mid] < r) lo = mid + 1;
      else hi = mid;
    }
    const a = indices[lo * 3] * VERTEX_FLOATS, b = indices[lo * 3 + 1] * VERTEX_FLOATS, c = indices[lo * 3 + 2] * VERTEX_FLOATS;
    const s = Math.sqrt(rand());
    const u = 1 - s, v = rand() * s, w = 1 - u - v;
    const o = i * POINT_FLOATS;
    for (let k = 0; k < 6; k += 1) out[o + k] = data[a + k] * u + data[b + k] * v + data[c + k] * w;
    for (let k = 6; k < 10; k += 1) out[o + k] = rand();
  }
  return { data: out, count, area: total };
}

/** Random points inside an ellipsoid: the undefined haze where the engine will be. */
export function hazePoints(count, rx, ry, rz, rand) {
  const out = new Float32Array(count * POINT_FLOATS);
  for (let i = 0; i < count; i += 1) {
    let x = 0, y = 0, z = 0, d = 2;
    while (d > 1) {
      x = rand() * 2 - 1;
      y = rand() * 2 - 1;
      z = rand() * 2 - 1;
      d = x * x + y * y + z * z;
    }
    const o = i * POINT_FLOATS;
    out[o] = x * rx;
    out[o + 1] = y * ry;
    out[o + 2] = z * rz;
    out[o + 3] = 0;
    out[o + 4] = 1;
    out[o + 5] = 0;
    for (let k = 6; k < 10; k += 1) out[o + k] = rand();
  }
  return { data: out, count };
}
