// The scrolling chart: the last minute of bench time as four lanes (speed, mixture, spark
// advance, throttle), fed from /api/trace. Samples are kept in fixed ring buffers, so a long
// run costs no more memory than a short one.

import { fixed, int, percent } from './format.js';

const CAPACITY = 3200; // a little over the 60 s the server holds at one sample every 20 ms
const WINDOW_S = 60;
const BONE = '233, 227, 213';
const FONT = '10px ui-monospace, "Cascadia Mono", Consolas, monospace';
const LABEL_FONT = '600 9.5px "Segoe UI", system-ui, sans-serif';

const LANES = [
  { key: 'rpm', label: 'SPEED', color: `rgb(${BONE})`, text: (v) => `${int(v)} rpm`, range: (lo, hi) => [0, Math.max(1500, hi * 1.08)] },
  { key: 'lambda', label: 'MIXTURE', color: '#8ea3b9', text: (v) => (v > 0 ? `λ ${fixed(v, 2)}` : 'sensor not ready'), range: (lo, hi) => [Math.min(0.7, lo), Math.max(1.3, hi)], guide: 1, gaps: true },
  { key: 'adv', label: 'SPARK ADVANCE', color: '#f0a030', text: (v) => `${fixed(v, 1)}°`, range: (lo, hi) => [Math.min(-10, lo), Math.max(40, hi)], guide: 0 },
  { key: 'throttle', label: 'THROTTLE', color: `rgba(${BONE}, 0.75)`, text: (v) => percent(v, 1), range: (lo, hi) => [0, Math.max(0.1, hi * 1.1)] },
];

export function createTrace(canvas, statusEl) {
  const ctx = canvas.getContext('2d');
  const box = { w: 0, h: 0 };
  const cols = { t: new Float32Array(CAPACITY) };
  for (const lane of LANES) cols[lane.key] = new Float32Array(CAPACITY);
  let head = 0; // index of the oldest sample
  let count = 0;
  let lastT = -1;
  let onScreen = true; // the chart sits below the first screen, so it is only drawn while in view

  function reset() {
    head = 0;
    count = 0;
    lastT = -1;
    draw();
  }

  /** Adds the columns of one /api/trace reply. Returns the newest time held, to ask from next. */
  function append(data) {
    for (let k = 0; k < data.t.length; k += 1) {
      const t = data.t[k];
      if (t <= lastT + 0.001) continue; // the server rounds times, so the last sample can come twice
      const i = (head + count) % CAPACITY;
      cols.t[i] = t;
      for (const lane of LANES) cols[lane.key][i] = data[lane.key][k];
      if (count < CAPACITY) count += 1;
      else head = (head + 1) % CAPACITY;
      lastT = t;
    }
    if (onScreen) draw();
    return lastT;
  }

  function draw() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = box.w, h = box.h;
    const pw = Math.round(w * dpr), ph = Math.round(h * dpr);
    if (canvas.width !== pw || canvas.height !== ph) {
      canvas.width = pw;
      canvas.height = ph;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (w < 60 || h < 60) return;

    const foot = 16;
    const laneH = (h - foot) / LANES.length;
    const tEnd = count > 0 ? lastT : 0;
    const tStart = tEnd - WINDOW_S;
    const x = (t) => ((t - tStart) / WINDOW_S) * w;

    LANES.forEach((lane, n) => {
      const top = n * laneH;
      const plotTop = top + 20, plotBottom = top + laneH - 6;
      const col = cols[lane.key];

      ctx.strokeStyle = `rgba(${BONE}, 0.1)`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.moveTo(0, Math.round(top) + 0.5);
      ctx.lineTo(w, Math.round(top) + 0.5);
      ctx.stroke();

      ctx.font = LABEL_FONT;
      ctx.letterSpacing = '1.4px';
      ctx.fillStyle = `rgba(${BONE}, 0.5)`;
      ctx.textAlign = 'left';
      ctx.textBaseline = 'alphabetic';
      ctx.fillText(lane.label, 0, top + 14);
      ctx.letterSpacing = '0px';
      if (count === 0) return;

      let lo = Infinity, hi = -Infinity;
      for (let k = 0; k < count; k += 1) {
        const v = col[(head + k) % CAPACITY];
        if (lane.gaps && v === 0) continue;
        if (v < lo) lo = v;
        if (v > hi) hi = v;
      }
      if (lo > hi) {
        lo = 0;
        hi = 1;
      }
      const [min, max] = lane.range(lo, hi);
      const y = (v) => plotBottom - ((v - min) / (max - min)) * (plotBottom - plotTop);

      if (lane.guide !== undefined) {
        ctx.strokeStyle = `rgba(${BONE}, 0.14)`;
        ctx.setLineDash([2, 4]);
        ctx.beginPath();
        ctx.moveTo(0, Math.round(y(lane.guide)) + 0.5);
        ctx.lineTo(w, Math.round(y(lane.guide)) + 0.5);
        ctx.stroke();
        ctx.setLineDash([]);
      }

      // Thousands of samples share a few hundred pixel columns. Each column is drawn once,
      // from its first value through its lowest and highest to its last.
      ctx.strokeStyle = lane.color;
      ctx.lineWidth = 1.2;
      ctx.lineJoin = 'bevel';
      ctx.beginPath();
      let pen = false, at = -1, first = 0, low = 0, high = 0, end = 0;
      const flush = () => {
        if (at < 0) return;
        if (pen) ctx.lineTo(at, first);
        else ctx.moveTo(at, first);
        if (high - low > 0.5) {
          ctx.lineTo(at, low);
          ctx.lineTo(at, high);
        }
        ctx.lineTo(at, end);
        pen = true;
        at = -1;
      };
      for (let k = 0; k < count; k += 1) {
        const i = (head + k) % CAPACITY;
        const v = col[i];
        if (lane.gaps && v === 0) {
          flush();
          pen = false;
          continue;
        }
        const px = Math.round(x(cols.t[i])), py = y(v);
        if (px !== at) {
          flush();
          at = px;
          first = py;
          low = py;
          high = py;
        }
        if (py < low) low = py;
        if (py > high) high = py;
        end = py;
      }
      flush();
      ctx.stroke();

      const latest = col[(head + count - 1) % CAPACITY];
      ctx.font = FONT;
      ctx.fillStyle = `rgb(${BONE})`;
      ctx.textAlign = 'right';
      ctx.fillText(lane.text(latest), w, top + 14);
    });

    ctx.font = FONT;
    ctx.fillStyle = `rgba(${BONE}, 0.5)`;
    ctx.textBaseline = 'alphabetic';
    ctx.textAlign = 'left';
    ctx.fillText(`−${WINDOW_S} s`, 0, h - 2);
    ctx.textAlign = 'center';
    ctx.fillText(`−${WINDOW_S / 2} s`, w / 2, h - 2);
    ctx.textAlign = 'right';
    ctx.fillText('now', w, h - 2);
    statusEl.textContent = count > 0 ? `bench time, sampled every 20 ms · now ${fixed(lastT, 1)} s` : '';
  }

  new ResizeObserver((entries) => {
    box.w = entries[0].contentRect.width;
    box.h = entries[0].contentRect.height;
    draw();
  }).observe(canvas);
  new IntersectionObserver((entries) => {
    onScreen = entries[0].isIntersecting;
    if (onScreen) draw();
  }).observe(canvas);

  return { append, reset };
}
