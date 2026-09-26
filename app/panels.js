// The text panels: wake-up order, the ECU's narration, part certainties, live readouts, the
// model inside the ECU, the safety core, the 360-degree methods and the REVEAL table.
// Nothing is worked out here beyond formatting: every value is read from the server's state.

import { bar, el, facts, mark, put, setBar } from './dom.js';
import { MISSING, count, fixed, int, percent } from './format.js';

const $ = (id) => document.getElementById(id);

const STEP_WORDS = { done: 'done', active: 'now', waiting: 'waiting', refused: 'refused' };

const HOLD_WORDS = {
  Free: 'Outputs follow the ECU, inside the on-time rules.',
  Held: 'Only test pulses and relay current get through.',
  Dead: 'Nothing is driven at all.',
};

const METHODS = [
  ['crank_rhythm', 'Crank rhythm'],
  ['cam', 'Cam signal'],
  ['map_pulses', 'Manifold pulses'],
  ['spark_gap', 'Spark-gap sensing'],
  ['test_fire', 'Test firing'],
];

const MODEL_CERTS = [
  ['air', 'Air'],
  ['throttle', 'Throttle'],
  ['torque', 'Torque'],
  ['burn', 'Burn'],
  ['knock', 'Knock'],
];

const PART_ROWS = [
  ['crank', 'Crank, wheel'],
  ['block', 'Block'],
  ['pistons', 'Pistons'],
  ['coils', 'Coils'],
  ['injectors', 'Injectors'],
  ['throttle', 'Throttle'],
  ['manifold', 'Manifold'],
  ['cam', 'Cam'],
  ['wideband', 'Wideband'],
  ['pump', 'Pump relay'],
  ['air_model', 'Air model'],
  ['burn_model', 'Burn model'],
];

const OUTCOME_WORDS = {
  correct: 'It read the engine correctly.',
  wrong: 'It got something wrong.',
  refused: 'It refused, and said why.',
  unfinished: 'It had not finished.',
};

const COUNTERS = [
  ['burns', 'Firings that burned'],
  ['misfires', 'Misfires'],
  ['knock_events', 'Knock events'],
  ['knock_heavy', 'Heavy knock'],
  ['backfires', 'Backfires'],
  ['early_fires', 'Early firings'],
  ['reversals', 'Reversals'],
  ['overrev_ticks', 'Ticks above the rev ceiling'],
  ['coil_over_ticks', 'Ticks with a coil on too long'],
  ['probe_sparks', 'Sparks during the wire check'],
];

const yesNo = (b) => (b ? 'yes' : 'no');
const temp = (c) => (c === null ? 'no sender alive' : `${fixed(c, 1)} °C`);

/** A short, factual line under the step the ECU is on. */
function stepDetail(state, k) {
  const { live, belief, phase } = state;
  if (k === 0) return `feeling: ${percent(live.probe_progress)}`;
  if (k === 1) {
    if (phase === 'WaitCrank') return 'waiting for the starter';
    if (phase === 'Stopped') return 'engine stopped';
    const cycles = `${int(live.rhythm_cycles)} compression cycles watched`;
    return belief.wheel.known ? `wheel ${belief.wheel.slots}−${belief.wheel.missing} · ${cycles}` : cycles;
  }
  if (k === 4) {
    const drivers = belief.outputs.filter((o) => o.class === 'Coil' || o.class === 'Injector');
    return `${drivers.filter((o) => o.slot >= 0).length} of ${drivers.length} coils and injectors placed`;
  }
  if (k === 5) return state.mode === 'Futures' ? 'futures engine in control' : 'plain loops in control';
  return '';
}

function buildCertList(dl, rows) {
  const made = {};
  for (const [key, label] of rows) {
    const row = el('div', 'cert');
    const track = bar();
    const dd = el('dd', '', MISSING);
    row.append(el('dt', '', label), track, dd);
    dl.appendChild(row);
    made[key] = { track, dd };
  }
  return made;
}

export function createPanels() {
  const stepsEl = $('steps');
  const logEl = $('log');
  const steps = [];
  let logKeys = [];

  const partCerts = buildCertList($('cert-list'), PART_ROWS);
  const modelCerts = buildCertList($('model-certs'), MODEL_CERTS);

  const methodRows = METHODS.map(([key, label]) => {
    const li = el('li');
    const note = el('span');
    li.append(el('i'), el('span', '', label), note);
    $('methods').appendChild(li);
    return { key, li, note };
  });

  let revealRows = [];

  function paintSteps(state) {
    if (steps.length !== state.steps.length) {
      stepsEl.textContent = '';
      steps.length = 0;
      for (const step of state.steps) {
        const li = el('li', 'step');
        const name = el('span', 'step-name', step.name);
        const word = el('span', 'step-state');
        const detail = el('span', 'step-detail');
        li.append(el('span', 'step-mark'), name, word, detail);
        stepsEl.appendChild(li);
        steps.push({ li, name, word, detail });
      }
    }
    state.steps.forEach((step, k) => {
      const row = steps[k];
      const cls = `step is-${step.state}`;
      if (row.li.className !== cls) row.li.className = cls;
      put(row.name, step.name);
      put(row.word, STEP_WORDS[step.state] ?? step.state);
      const detail = step.state === 'active' ? stepDetail(state, k) : '';
      put(row.detail, detail);
      row.detail.hidden = detail === '';
    });
  }

  function logLine(entry) {
    const bench = entry.text.startsWith('[bench] ');
    const p = el('p', `log-line${bench ? ' is-bench' : ''}${entry.text.startsWith('I will not go on.') ? ' is-refusal' : ''}`);
    const time = el('time', '', fixed(entry.t, 1));
    p.append(time, el('span', '', bench ? `Bench: ${entry.text.slice(8)}` : entry.text));
    return p;
  }

  /** Appends only the lines that are new, so the commentary reads as a running text. */
  function paintLog(log) {
    const keys = log.map((e) => `${e.t}|${e.text}`);
    const lastShown = logKeys[logKeys.length - 1];
    let from = lastShown === undefined ? -1 : keys.lastIndexOf(lastShown);
    if (from < 0) logEl.textContent = '';
    if (from === keys.length - 1 && logEl.childElementCount > 0) {
      logKeys = keys;
      return;
    }
    for (let i = from + 1; i < log.length; i += 1) logEl.appendChild(logLine(log[i]));
    while (logEl.childElementCount > 60) logEl.firstElementChild.remove();
    logKeys = keys;
    if (logPinned) logEl.scrollTop = logEl.scrollHeight;
  }

  // The newest line stays in view, also when the panel changes size, unless the reader has
  // scrolled back. Only a scroll the reader made counts: the page's own scrolling must not unpin it.
  let logPinned = true;
  let readerAt = -Infinity;
  const readerActed = () => {
    readerAt = performance.now();
  };
  for (const type of ['wheel', 'pointerdown', 'keydown', 'touchmove']) logEl.addEventListener(type, readerActed, { passive: true });
  logEl.addEventListener('scroll', () => {
    if (performance.now() - readerAt < 1500) logPinned = logEl.scrollHeight - logEl.scrollTop - logEl.clientHeight < 48;
  });
  new ResizeObserver(() => {
    if (logPinned) logEl.scrollTop = logEl.scrollHeight;
  }).observe(logEl);

  function paintCerts(parts) {
    for (const [key] of PART_ROWS) {
      const value = parts[key];
      const { track, dd } = partCerts[key];
      if (Array.isArray(value)) {
        if (value.length === 0) {
          setBar(track, 0);
          put(dd, MISSING);
          continue;
        }
        const lo = Math.min(...value), hi = Math.max(...value);
        setBar(track, lo);
        put(dd, hi - lo < 0.005 ? percent(lo) : `${fixed(lo * 100, 0)}–${percent(hi)}`);
      } else {
        setBar(track, value);
        put(dd, percent(value));
      }
    }
  }

  function paintLive(state) {
    const l = state.live;
    put($('r-rpm'), int(l.rpm));
    const futures = state.mode === 'Futures';
    facts($('readouts'), [
      ['In control', futures ? 'futures engine' : 'plain loops', futures ? 'is-known' : ''],
      [null],
      ['Mixture (lambda)', fixed(l.lambda, 2)],
      ['Mixture sensor', l.lambda_ok ? 'ready' : 'not ready', l.lambda_ok ? 'is-known' : ''],
      ['Mixture target', fixed(l.lambda_target, 2)],
      ['Fuel trim', `× ${fixed(l.trim, 3)}`],
      ['Fuel cut', l.fuel_cut ? 'on' : 'off'],
      [null],
      ['Spark advance', `${fixed(l.adv, 1)}°`],
      ['Knock retard', `${fixed(l.knock_retard, 1)}°`],
      ['Knocks heard', int(l.knocks_heard)],
      [null],
      ['Throttle', percent(l.throttle, 1)],
      ['Throttle target', percent(l.throttle_target, 1)],
      ['Pedal, as the ECU reads it', percent(l.pedal)],
      ['Idle target', `${int(l.idle_target)} rpm`],
      [null],
      ['Pulse width', `${fixed(l.pw_ms, 2)} ms`],
      ['Manifold pressure', `${fixed(l.map_v, 2)} V`],
      ['Battery', `${fixed(l.vbatt, 1)} V`],
      ['Hotter temperature sender', temp(l.temp_hot)],
      ['Colder temperature sender', temp(l.temp_cold)],
    ]);
  }

  function paintModel(m) {
    for (const [key] of MODEL_CERTS) {
      setBar(modelCerts[key].track, m.certainty[key]);
      put(modelCerts[key].dd, percent(m.certainty[key]));
    }
    facts($('model-facts'), [
      ['Air per cylinder, now', `${fixed(m.air_mg, 0)} mg`],
      ['Air per cylinder, wide open', `${fixed(m.air_wot_mg, 0)} mg`],
      ['Load', percent(m.load)],
      ['Air lessons', count(m.air_updates)],
      ['Throttle lessons', count(m.throttle_updates)],
      ['Lessons rejected', int(m.rejects)],
      [null],
      ['Torque model', m.torque_ready ? 'ready' : 'not yet', m.torque_ready ? 'is-known' : ''],
      ['Torque gain', fixed(m.gain, 1)],
      ['Friction', fixed(m.friction, 0)],
      ['Drag', fixed(m.drag, 1)],
      [null],
      ['Best-torque spark', `${fixed(m.mbt_deg, 1)}°`],
      ['Windows searched for it', int(m.mbt_windows)],
      ['Knock ceiling', `${fixed(m.knock_cap_deg, 1)}°`],
      ['Quiet firings heard', count(m.knock_quiet)],
      ['Knocking firings heard', count(m.knock_heard)],
    ]);
  }

  function paintSafety(safety) {
    const hold = $('safety-hold');
    const words = HOLD_WORDS[safety.hold] ?? '';
    if (hold.dataset.hold !== safety.hold) {
      hold.dataset.hold = safety.hold;
      hold.textContent = '';
      hold.append(el('b', '', safety.hold), ` ${words}`);
      hold.classList.toggle('is-held', safety.hold !== 'Free');
    }
    const t = safety.trips;
    facts($('safety-facts'), [
      ['Armed', yesNo(safety.armed)],
      ['Speed, as the core reads it', `${int(safety.rpm)} rpm`],
      ['Overheated', yesNo(safety.overheated)],
      [null],
      ['Watchdog trips', int(t.watchdog)],
      ['Cuts while held', int(t.held_cuts)],
      ['Crank signal lost', int(t.crank_lost)],
      ['Rev limit', int(t.rev_limit)],
      ['Coil on too long', int(t.coil_on_time)],
      ['Injector on too long', int(t.injector_on_time)],
      ['Overheat', int(t.overheat)],
      ['Knock', int(t.knock)],
    ]);
  }

  let findingCount = -1;
  function paintDoctor(d) {
    $('doctor').hidden = !d;
    if (!d) {
      findingCount = -1;
      return;
    }
    const n = d.findings.length;
    let status = 'Nothing has changed since it was well.';
    if (!d.watching) status = d.waiting_for ? `Waiting for ${d.waiting_for}. ${percent(d.learned)} of its healthy past written down.` : '';
    else if (d.asking) status = 'Asking one cylinder at a time: a little more fuel, or a little less.';
    else if (n) status = n === 1 ? 'One thing has changed.' : `${n} things have changed.`;
    put($('doctor-status'), status);
    if (n !== findingCount) {
      findingCount = n;
      const list = $('doctor-findings');
      list.textContent = '';
      for (const f of d.findings) {
        const li = list.appendChild(el('li'));
        li.appendChild(el('p', '', f.words));
        const asked = f.answer ? ` When asked, it answered with ${percent(Math.abs(f.answer))} ${f.answer > 0 ? 'more' : 'less'} work.` : '';
        li.appendChild(el('small', '', `Changed by ${percent(Math.abs(f.change))}, ${fixed(Math.abs(f.sigmas), 0)} times its usual scatter. ${percent(f.confidence)} sure.${asked}`));
      }
    }
    const box = $('faults');
    if (box.children.length !== d.faults.length) {
      box.textContent = '';
      for (const f of d.faults) {
        const b = box.appendChild(el('button', 'btn', f.words));
        b.type = 'button';
        b.dataset.fault = f.key;
        b.title = `Full size: ${f.full_size}`;
      }
    }
    d.faults.forEach((f, i) => {
      box.children[i].disabled = f.on;
    });
  }

  function paintMethods(m) {
    for (const row of methodRows) {
      const on = Boolean(m[row.key]);
      row.li.classList.toggle('is-on', on);
      put(row.note, on ? 'could tell' : 'could not');
    }
    facts($('methods-facts'), [['Spark-gap margin, worst coil', m.spark_ratio > 0 ? fixed(m.spark_ratio, 2) : MISSING]]);
  }

  function paintReveal(truth) {
    const section = $('reveal');
    if (!truth) {
      section.hidden = true;
      return;
    }
    section.hidden = false;
    const outcome = $('reveal-outcome');
    put(outcome, OUTCOME_WORDS[truth.outcome] ?? truth.outcome);
    const cls = `reveal-outcome is-${truth.outcome}`;
    if (outcome.className !== cls) outcome.className = cls;
    put($('reveal-label'), `The hidden engine: ${truth.label}`);

    const wrong = $('reveal-wrong');
    const wrongText = truth.what_is_wrong.join('\n');
    if (wrong.dataset.text !== wrongText) {
      wrong.dataset.text = wrongText;
      wrong.textContent = '';
      for (const line of truth.what_is_wrong) wrong.appendChild(el('li', '', line));
    }

    const body = $('reveal-rows');
    if (revealRows.length !== truth.rows.length || revealRows.some((r, i) => r.item !== truth.rows[i].item)) {
      body.textContent = '';
      revealRows = truth.rows.map((row) => {
        const tr = el('tr');
        const believed = el('td'), actual = el('td'), verdict = el('td', 'mark-col');
        tr.append(el('td', '', row.item), believed, actual, verdict);
        body.appendChild(tr);
        return { item: row.item, tr, believed, actual, verdict, ok: undefined };
      });
    }
    truth.rows.forEach((row, i) => {
      const made = revealRows[i];
      put(made.believed, row.believed);
      put(made.actual, row.actual);
      if (made.ok !== row.ok) {
        made.ok = row.ok;
        made.verdict.textContent = '';
        made.verdict.appendChild(mark(row.ok === null ? 'dash' : row.ok ? 'tick' : 'cross'));
        made.tr.className = row.ok === false ? 'is-wrong' : '';
      }
    });

    const e = truth.engine;
    facts($('reveal-engine'), [
      ['Speed', `${int(e.rpm)} rpm`],
      ['Manifold pressure', `${fixed(e.map_kpa, 1)} kPa`],
      ['Mixture in the exhaust', fixed(e.lambda, 2)],
      ['Coolant', `${fixed(e.coolant_c, 1)} °C`],
      ['Torque at the crank', `${fixed(e.torque_nm, 1)} N·m`],
      ['Fuel burned', `${fixed(e.fuel_g, 1)} g`],
    ]);
    facts($('reveal-counters'), COUNTERS.map(([key, label]) => [label, count(truth.counters[key])]));
  }

  /** Redraws every panel. `state` is null until the server has answered. */
  function update(state) {
    const live = Boolean(state && state.hidden);
    $('wake').hidden = !live;
    $('design').hidden = live;
    $('certs').hidden = !live;
    if (!live) {
      logKeys = [];
      logEl.textContent = '';
      paintReveal(null);
      paintDoctor(null);
      return;
    }
    paintSteps(state);
    paintLog(state.log);
    paintCerts(state.belief.parts);
    paintLive(state);
    paintModel(state.belief.model);
    paintSafety(state.safety);
    paintMethods(state.belief.methods360);
    paintDoctor(state.doctor);
    paintReveal(state.truth);
  }

  return { update };
}
