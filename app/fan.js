// The futures fan and the black box. Before every spark the ECU runs a set of possible
// futures and picks one. The engine fires far faster than a screen can show, so this panel
// draws the latest decision it is told about, lets you scrub back through the ones the black
// box still holds, and prints the ECU's own account of why it chose as it did.
//
// The black box records the chosen future firing by firing, and only the end speed of the
// others. So the chosen path is drawn as recorded, and each other future is drawn as that
// path bent steadily towards its own end speed: the smallest assumption that reaches it.

import { api } from './api.js';
import { attr, cssVar, el, facts, put } from './dom.js';
import { MISSING, count, fixed, int, ordinal, percent, seconds, signed } from './format.js';

const $ = (id) => document.getElementById(id);

const BONE = '233, 227, 213';
const AMBER = '#f0a030';
const RED = '#e5484d';
const FONT = '10px ui-monospace, "Cascadia Mono", Consolas, monospace';

const EMPTY_DESIGN = 'Nothing to decide yet. The futures engine takes the controls once the engine runs and its model agrees with the mixture sensor.';
const EMPTY_BOOT = 'No futures yet. Plain feedback loops run the engine until its model agrees with the mixture sensor.';

/** A round step for axis ticks: 1, 2 or 5 times a power of ten. */
function niceStep(span, target) {
  const raw = span / target;
  const pow = 10 ** Math.floor(Math.log10(raw));
  const unit = raw / pow;
  return (unit < 1.5 ? 1 : unit < 3.5 ? 2 : unit < 7.5 ? 5 : 10) * pow;
}

export function createFan() {
  const canvas = $('fan');
  const ctx = canvas.getContext('2d');
  const scrub = $('scrub');
  const liveBtn = $('btn-live');
  const box = { w: 0, h: 0, dpr: 1 };

  let follow = true; // showing the newest decision, not a scrubbed one
  let wanted = 0; // the spark the scrubber points at
  let record = null; // the black-box record on screen
  let oldest = 0;
  let newest = -1; // -1: the black box is empty
  let stats = null; // state.futures
  let inControl = false; // the futures engine has the controls and the engine is running
  let busy = false;
  let asked = 0;
  let session = 0;
  const scale = { lo: 0, hi: 1, set: false };

  function forget() {
    session += 1;
    follow = true;
    record = null;
    newest = -1;
    oldest = 0;
    stats = null;
    scale.set = false;
  }

  function accept(reply, seq) {
    if (!follow && seq !== wanted) return; // an answer to a spark the scrubber has already left
    if (reply.found) {
      record = reply;
      if (!inControl) {
        oldest = reply.oldest;
        newest = reply.total - 1;
      }
    } else if (reply.total > 0) {
      record = { found: false, seq, oldest: reply.oldest };
      oldest = reply.oldest;
    } else {
      record = null;
    }
    paint();
  }

  /** Asks the black box for a record when one is due. One request at a time. */
  function fetchIfDue() {
    if (busy || !stats || stats.decisions === 0) return;
    const now = performance.now();
    const age = now - asked;
    let due;
    if (follow) due = age > (inControl ? 180 : 900);
    else if (!record || record.seq !== wanted) due = true;
    else due = record.found && !record.outcome.known && age > 600; // the outcome arrives a moment after the spark
    if (!due) return;
    busy = true;
    asked = now;
    const seq = follow ? undefined : wanted;
    const from = session;
    api.blackbox(seq)
      .then((reply) => {
        if (from === session) accept(reply, seq);
      })
      .catch(() => {}) // the state poll already reports a lost server
      .finally(() => {
        busy = false;
      });
  }

  // ---- drawing ----

  function fit() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.round(box.w * dpr), h = Math.round(box.h * dpr);
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    box.dpr = dpr;
  }

  function aimScale(rec) {
    let lo = rec.belief.rpm, hi = rec.belief.rpm;
    for (const c of rec.candidates) {
      lo = Math.min(lo, c.rpm_end);
      hi = Math.max(hi, c.rpm_end);
    }
    for (const v of rec.path_rpm) {
      lo = Math.min(lo, v);
      hi = Math.max(hi, v);
    }
    const span = Math.max(hi - lo, 24);
    const mid = (hi + lo) / 2;
    lo = mid - span * 0.62;
    hi = mid + span * 0.62;
    const far = Math.abs(lo - scale.lo) + Math.abs(hi - scale.hi) > (scale.hi - scale.lo) * 0.8;
    if (!scale.set || !follow || far) {
      scale.lo = lo;
      scale.hi = hi;
      scale.set = true;
    } else {
      scale.lo += (lo - scale.lo) * 0.3;
      scale.hi += (hi - scale.hi) * 0.3;
    }
  }

  function draw() {
    fit();
    const { w, h, dpr } = box;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    if (!record || !record.found || record.candidates.length === 0 || w < 80) return;

    aimScale(record);
    const cands = record.candidates;
    const steps = Math.max(1, record.path_rpm.length);
    const left = 50, right = 118, top = 12, bottom = 22;
    const x = (k) => left + ((w - left - right) * k) / steps;
    const y = (rpm) => top + (h - top - bottom) * (1 - (rpm - scale.lo) / (scale.hi - scale.lo));
    const now = record.belief.rpm;

    ctx.font = FONT;
    ctx.lineWidth = 1;
    ctx.textBaseline = 'middle';

    // Speed ticks.
    const step = niceStep(scale.hi - scale.lo, 3);
    ctx.textAlign = 'right';
    for (let v = Math.ceil(scale.lo / step) * step; v <= scale.hi; v += step) {
      const yy = Math.round(y(v)) + 0.5;
      ctx.strokeStyle = `rgba(${BONE}, 0.08)`;
      ctx.beginPath();
      ctx.moveTo(left, yy);
      ctx.lineTo(w - right, yy);
      ctx.stroke();
      ctx.fillStyle = `rgba(${BONE}, 0.5)`;
      ctx.fillText(int(v), left - 8, yy);
    }

    // One tick per firing ahead.
    ctx.textAlign = 'center';
    ctx.textBaseline = 'alphabetic';
    for (let k = 0; k <= steps; k += 1) {
      const xx = Math.round(x(k)) + 0.5;
      ctx.strokeStyle = `rgba(${BONE}, ${k === 0 ? 0.24 : 0.06})`;
      ctx.beginPath();
      ctx.moveTo(xx, top);
      ctx.lineTo(xx, h - bottom);
      ctx.stroke();
      ctx.fillStyle = `rgba(${BONE}, 0.5)`;
      if (k === 0) ctx.fillText('now', xx, h - 6);
      else if (steps <= 12 || k % 2 === 0) ctx.fillText(String(k), xx, h - 6);
    }
    ctx.textAlign = 'left';
    ctx.fillText('firings ahead', x(steps) + 12, h - 6);

    // One curve per future: the chosen path, bent steadily towards that future's own end speed.
    const best = cands[record.best];
    const shaped = Boolean(best) && !record.fallback && record.path_rpm.length === steps;
    const trace = (c) => {
      ctx.moveTo(x(0), y(now));
      if (!shaped) return ctx.lineTo(x(steps), y(c.rpm_end));
      const bend = c.rpm_end - best.rpm_end;
      for (let k = 1; k <= steps; k += 1) ctx.lineTo(x(k), y(record.path_rpm[k - 1] + (bend * k) / steps));
      return undefined;
    };

    // The futures that were kept, then the ones that broke a limit.
    ctx.strokeStyle = `rgba(${BONE}, 0.3)`;
    ctx.beginPath();
    cands.forEach((c, i) => {
      if (c.safe && i !== record.best) trace(c);
    });
    ctx.stroke();

    ctx.strokeStyle = RED;
    ctx.setLineDash([4, 3]);
    ctx.beginPath();
    for (const c of cands) {
      if (!c.safe) trace(c);
    }
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.beginPath();
    for (const c of cands) {
      if (c.safe) continue;
      const ex = x(steps), ey = y(c.rpm_end);
      ctx.moveTo(ex - 3.5, ey - 3.5);
      ctx.lineTo(ex + 3.5, ey + 3.5);
      ctx.moveTo(ex + 3.5, ey - 3.5);
      ctx.lineTo(ex - 3.5, ey + 3.5);
    }
    ctx.stroke();

    // The chosen future, firing by firing.
    if (best && !record.fallback) {
      ctx.strokeStyle = AMBER;
      ctx.fillStyle = AMBER;
      ctx.lineWidth = 2;
      ctx.beginPath();
      ctx.moveTo(x(0), y(now));
      record.path_rpm.forEach((v, k) => ctx.lineTo(x(k + 1), y(v)));
      ctx.stroke();
      ctx.lineWidth = 1;
      record.path_rpm.forEach((v, k) => {
        ctx.beginPath();
        ctx.arc(x(k + 1), y(v), k === steps - 1 ? 3.2 : 1.8, 0, Math.PI * 2);
        ctx.fill();
      });
      const ey = Math.min(h - bottom - 10, Math.max(top + 6, y(best.rpm_end)));
      ctx.textBaseline = 'middle';
      ctx.fillText('chosen', x(steps) + 12, ey - 6);
      ctx.fillText(`${int(best.rpm_end)} rpm`, x(steps) + 12, ey + 7);
    }

    // Where the engine is now.
    ctx.fillStyle = `rgb(${BONE})`;
    ctx.beginPath();
    ctx.arc(x(0), y(now), 2.6, 0, Math.PI * 2);
    ctx.fill();
  }

  // ---- text around the fan ----

  function legendKey(cls, text) {
    const span = el('span');
    span.append(el('i', `key ${cls}`), text);
    return span;
  }

  function paintLegend(rec) {
    const legend = $('fan-legend');
    const cands = rec.candidates;
    const rejected = cands.filter((c) => !c.safe).length;
    const best = cands[rec.best];
    const kept = cands.length - rejected - (best && best.safe ? 1 : 0);
    const key = `${kept}|${rejected}|${rec.fallback}`;
    if (legend.dataset.key !== key) {
      legend.dataset.key = key;
      legend.textContent = '';
      const keys = el('span', 'legend-keys');
      keys.append(legendKey('', rec.fallback ? 'none chosen' : 'chosen'), legendKey('key-kept', `${kept} kept`), legendKey('key-rejected', `${rejected} rejected`));
      legend.append(keys, el('b'));
    }
    const line = rec.fallback || !best
      ? 'None fitted in the time allowed. It kept the last safe answer.'
      : `Spark ${signed(best.da, 1)}° · throttle ${signed(best.dt * 100, 2)} % · mixture ${fixed(best.lambda, 2)} · knock risk ${percent(best.pk, 1)}`;
    put(legend.lastElementChild, line);
    attr(canvas, 'aria-label', `Fan of ${cands.length} possible futures over ${rec.path_rpm.length} firings. ${rejected} rejected. ${rec.fallback || !best ? 'None chosen.' : `The chosen one ends at ${int(best.rpm_end)} rpm.`}`);
    attr(canvas, 'title', 'The chosen future is recorded firing by firing. Of the others only the end speed is recorded: each is drawn as the chosen path bent steadily towards its own end.');
  }

  function paintBudget(rec) {
    const text = $('budget-text');
    $('budget-fill').parentElement.hidden = false;
    cssVar($('budget-fill'), 'width', `${Math.min(100, (100 * rec.used) / Math.max(1, rec.budget)).toFixed(1)}%`);
    const line = `${count(rec.used)} of ${count(rec.budget)} budgeted cycles · ${count(rec.n_eval)} futures run`;
    const cut = rec.truncated ? ' · cut short by the budget' : '';
    let totals = '';
    if (stats) {
      totals = `${count(stats.decisions)} decisions · ${count(stats.truncated)} cut short · ${count(stats.fallbacks)} fell back`;
      if (stats.none_safe !== undefined) totals += ` · ${count(stats.none_safe)} none safe`;
    }
    const key = `${line}|${cut}|${totals}`;
    if (text.dataset.key === key) return;
    text.dataset.key = key;
    text.textContent = '';
    const now = el('span', '', line);
    if (cut) now.append(el('span', 'cut', cut));
    text.append(now, el('span', '', totals));
  }

  function paintWhy(rec) {
    const b = rec.belief, o = rec.outcome;
    const why = $('why-text');
    put(why, rec.why);
    why.classList.remove('is-quiet');
    $('why-facts').hidden = false;
    facts($('why-facts'), [
      ['Speed believed', `${int(b.rpm)} rpm`],
      ['Spark sent', `${fixed(rec.adv_sent, 1)}°`],
      ['Air per cylinder', `${fixed(b.air_mg, 0)} ± ${fixed(b.air_sd, 1)} mg`],
      ['Pulse width sent', `${fixed(rec.pw_ms, 2)} ms`],
      ['Load', percent(b.load)],
      ['Work done', o.known ? `${fixed(o.work, 1)} of ${fixed(o.work_pred, 1)} predicted` : 'not in yet'],
      ['Best-torque spark', `${fixed(b.mbt_adv, 1)}°`],
      ['Knocked', o.known ? (o.knocked ? 'yes' : 'no') : MISSING, o.known && o.knocked ? 'is-bad' : ''],
      ['Knock ceiling', `${fixed(b.knock_cap, 1)}°`],
      ['Mixture after', o.known ? fixed(o.lambda, 2) : MISSING],
      ['Manifold', `${fixed(b.map_v, 2)} V`],
      ['Mixture read', b.lambda > 0 ? fixed(b.lambda, 2) : 'sensor not ready'],
      ['Throttle', percent(b.throttle, 1)],
      ['Pedal', percent(b.pedal)],
    ]);
  }

  function quiet(message, whyMessage) {
    put($('fan-empty'), message);
    const legend = $('fan-legend');
    legend.textContent = '';
    legend.dataset.key = '';
    const budget = $('budget-text');
    budget.textContent = '';
    budget.dataset.key = '';
    cssVar($('budget-fill'), 'width', '0%');
    $('budget-fill').parentElement.hidden = true;
    const why = $('why-text');
    put(why, whyMessage);
    why.classList.add('is-quiet');
    $('why-facts').hidden = true;
    attr(canvas, 'aria-label', message);
  }

  function paintScrub() {
    const has = newest >= 0;
    scrub.disabled = !has;
    liveBtn.disabled = !has;
    attr(liveBtn, 'aria-pressed', String(follow));
    if (!has) {
      put($('scrub-out'), 'empty');
      cssVar(scrub, '--fill', '0%');
      return;
    }
    const at = follow ? newest : Math.min(newest, Math.max(oldest, wanted));
    attr(scrub, 'min', String(oldest));
    attr(scrub, 'max', String(newest));
    if (Number(scrub.value) !== at) scrub.value = String(at);
    cssVar(scrub, '--fill', `${newest > oldest ? ((100 * (at - oldest)) / (newest - oldest)).toFixed(1) : 100}%`);
    put($('scrub-out'), follow ? `sparks ${count(oldest)} to ${count(newest)}` : `spark ${count(wanted)} · ${count(newest - wanted)} back`);
  }

  function paint() {
    paintScrub();
    if (!stats) {
      put($('fan-status'), '');
      put($('why-status'), '');
      quiet(EMPTY_DESIGN, 'Scrub back to any spark and the ECU says why it chose as it did.');
    } else if (!record) {
      put($('fan-status'), '');
      put($('why-status'), '');
      quiet(EMPTY_BOOT, 'No decision in the black box yet.');
    } else if (!record.found) {
      put($('fan-status'), `Spark ${count(record.seq)}`);
      put($('why-status'), '');
      quiet(`Spark ${count(record.seq)} has left the black box. The oldest it still holds is ${count(record.oldest)}.`, 'That record is gone.');
    } else {
      const when = `spark ${count(record.seq)} · ${seconds(record.t)} · ${ordinal(record.slot + 1)} to fire`;
      const lead = !follow ? 'Scrubbed back' : inControl ? 'Latest decision' : 'Last decision made';
      put($('fan-status'), `${lead} · ${when}`);
      put($('why-status'), follow ? (inControl ? 'latest decision' : 'last decision made') : `spark ${count(record.seq)}`);
      put($('fan-empty'), '');
      paintLegend(record);
      paintBudget(record);
      paintWhy(record);
    }
    draw();
  }

  scrub.addEventListener('input', () => {
    follow = false;
    wanted = Number(scrub.value);
    paintScrub();
    fetchIfDue();
  });
  liveBtn.addEventListener('click', () => {
    follow = true;
    asked = 0;
    paintScrub();
    fetchIfDue();
  });
  new ResizeObserver((entries) => {
    box.w = entries[0].contentRect.width;
    box.h = entries[0].contentRect.height;
    draw();
  }).observe(canvas);

  /** Called on every state poll. `state` is null or not hidden before HIDE. */
  function update(state) {
    if (!state || !state.hidden) {
      if (stats) forget();
      paint();
      return;
    }
    const f = state.futures;
    if (stats && f.decisions < stats.decisions) forget(); // a new engine was hidden
    stats = f;
    inControl = f.active && state.phase === 'Running';
    if (f.active) {
      oldest = f.oldest_seq;
      newest = f.seq;
    } else if (f.decisions === 0) {
      newest = -1;
      record = null;
    }
    fetchIfDue();
    paint();
  }

  return { update };
}
