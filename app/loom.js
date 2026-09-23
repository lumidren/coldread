// The loom: the ECU's 34 loose wires and its four keyed plugs. A wire stays dim and unnamed
// until the ECU has worked out what is on it. Then it lights up and takes its name.
// Clicking a wire pulls its plug out, or pushes it back. Every word and number in a row
// comes from the server's state; this file only decides how to lay it out.

import { attr, bar, cssVar, el, mark, put, setBar } from './dom.js';
import { fixed, ordinal, percent } from './format.js';

const OUTPUT_WORDS = {
  Open: 'Open',
  Coil: 'Coil',
  Injector: 'Injector',
  LowZ: 'Low-resistance injector',
  Relay: 'Relay',
  Solenoid: 'Solenoid',
  Odd: 'Draws current, fits no class',
};

const ROLE_WORDS = {
  Unused: 'nothing',
  Map: 'Manifold pressure',
  Throttle: 'Throttle',
  Pedal: 'Pedal',
  Temp: 'Temperature',
  Rising: 'Rises with speed',
  Battery: 'Battery',
};

// What the wire feels like electrically, before the ECU knows what it is for.
const FEEL_WORDS = {
  Thermistor: 'a resistance to ground',
  Pot: 'a potentiometer',
  Active: 'a powered sensor',
  Rail: 'sits on the 5 V rail',
};

const MARKS = { correct: 'tick', wrong: 'cross', unknown: 'dash' };

function outputRow(o, i) {
  if (o.class === 'Unknown') return { state: 'unknown', what: '?', detail: `Output ${i + 1}: not identified yet.` };
  let what = OUTPUT_WORDS[o.class] ?? o.class;
  let wire = o.class === 'Relay' ? 'pump' : null;
  let second = null;
  if ((o.class === 'Coil' || o.class === 'Injector') && o.slot >= 0) {
    const coil = o.class === 'Coil';
    what += `, ${coil ? 'fires' : 'feeds'} ${ordinal(o.slot + 1)}`;
    wire = `${coil ? 'coil' : 'inj'}:${o.slot}`;
    second = o.slot_certainty;
  }
  const used = o.class !== 'Open';
  let detail = `Output ${i + 1}: ${what}. What it is: ${percent(o.certainty)}.`;
  if (second !== null) detail += ` Which cylinder: ${percent(second)}.`;
  if (used) detail += ` Measured ${fixed(o.r, 1)} Ω${o.l_mh > 0 ? ` and ${fixed(o.l_mh, 1)} mH` : ''}.`;
  return { state: used ? 'used' : 'idle', what, wire, first: o.certainty, second, shown: second ?? o.certainty, side: used ? `${fixed(o.r, 1)} Ω` : '', detail };
}

function analogRow(a, i) {
  const side = `${fixed(a.v, 2)} V`;
  if (a.role === 'Unknown') {
    const feel = FEEL_WORDS[a.class];
    if (!feel) return { state: 'unknown', what: '?', side: a.class === 'Unknown' ? '' : side, detail: `Analogue input ${i + 1}: not identified yet.` };
    return { state: 'unknown', what: `? ${feel}`, first: a.certainty, shown: a.certainty, side, detail: `Analogue input ${i + 1}: ${feel}, ${percent(a.certainty)}. What it is for is not known yet.` };
  }
  const what = ROLE_WORDS[a.role] ?? a.role;
  const wire = { Map: 'manifold', Throttle: 'throttle' }[a.role] ?? null;
  return { state: a.role === 'Unused' ? 'idle' : 'used', what, wire, first: a.certainty, shown: a.certainty, side, detail: `Analogue input ${i + 1}: ${what}, ${percent(a.certainty)}.` };
}

function digitalRow(d, i) {
  const side = d.level ? 'high' : 'low';
  if (d.role !== 'Cam') return { state: 'unknown', what: '?', side, detail: `Digital input ${i + 1}: nothing the ECU uses, or not identified.` };
  return { state: 'used', what: 'Cam', wire: 'cam', first: d.certainty, shown: d.certainty, side, detail: `Digital input ${i + 1}: Cam, ${percent(d.certainty)}.` };
}

export function createLoom({ onPull, onPoint }) {
  const rows = [];
  const count = document.getElementById('loom-count');
  const hint = document.getElementById('loom-hint');

  function addRow(listId, kind, index, pin, name) {
    const btn = el('button', 'wire is-unknown');
    btn.type = 'button';
    btn.disabled = true;
    btn.style.setProperty('--i', String(rows.length));
    const row = {
      kind,
      index,
      name,
      keyed: listId === 'loom-keyed',
      btn,
      pulled: false,
      wire: null,
      what: el('span', 'what', '?'),
      side: el('span', 'side'),
      first: bar(),
      second: bar(),
      pct: el('span', 'pct'),
      markSlot: el('span', 'mark'),
      markKind: '',
      state: 'unknown',
    };
    const meter = el('span', 'meter');
    meter.append(row.first, row.second);
    btn.append(el('span', 'pin', pin), el('span', 'lead'), row.what, row.side, meter, row.pct, row.markSlot);
    btn.addEventListener('click', () => onPull(kind, index, !row.pulled));
    btn.addEventListener('pointerenter', () => onPoint(row.wire));
    btn.addEventListener('pointerleave', () => onPoint(null));
    btn.addEventListener('focus', () => onPoint(row.wire));
    btn.addEventListener('blur', () => onPoint(null));
    const li = el('li');
    li.appendChild(btn);
    document.getElementById(listId).appendChild(li);
    rows.push(row);
    return row;
  }

  const outs = Array.from({ length: 18 }, (_, i) => addRow('loom-out', 'out', i, String(i + 1), `Output ${i + 1}`));
  const ans = Array.from({ length: 12 }, (_, i) => addRow('loom-an', 'an', i, String(i + 1), `Analogue input ${i + 1}`));
  const dins = Array.from({ length: 4 }, (_, i) => addRow('loom-din', 'din', i, String(i + 1), `Digital input ${i + 1}`));
  const keyed = {
    wb: addRow('loom-keyed', 'wb', 0, 'W', 'Wideband sensor'),
    knock0: addRow('loom-keyed', 'knock', 0, 'K1', 'Knock sensor 1'),
    knock1: addRow('loom-keyed', 'knock', 1, 'K2', 'Knock sensor 2'),
    crank: addRow('loom-keyed', 'crank', 0, 'C', 'Crank sensor'),
  };

  function paint(row, view, pulled, live, verdict) {
    row.pulled = pulled;
    row.wire = view.wire ?? null;
    const state = `wire is-${view.state}${pulled ? ' is-pulled' : ''}`;
    if (row.btn.className !== state) row.btn.className = state;
    if (row.btn.disabled === live) row.btn.disabled = !live;
    put(row.what, view.what);
    put(row.side, pulled ? 'pulled' : view.side ?? '');
    setBar(row.first, view.first ?? 0);
    setBar(row.second, view.second ?? 0);
    row.second.hidden = view.second === null || view.second === undefined;
    put(row.pct, view.shown === undefined ? '' : percent(view.shown));
    cssVar(row.btn, '--c', (view.shown ?? 1).toFixed(2));
    attr(row.btn, 'aria-pressed', String(pulled));
    attr(row.btn, 'title', `${view.detail}${pulled ? ' Its plug is pulled out.' : ''}`);
    attr(row.btn, 'aria-label', `${row.name}: ${view.what === '?' ? 'not identified' : view.what}${pulled ? ', pulled out' : ''}`);
    const kind = MARKS[verdict] ?? '';
    if (kind !== row.markKind) {
      row.markKind = kind;
      const next = kind ? mark(kind) : el('span', 'mark');
      row.markSlot.replaceWith(next);
      row.markSlot = next;
    }
  }

  /** Redraws every wire from the server's state. Before HIDE nothing is connected. */
  function update(state) {
    const live = Boolean(state && state.hidden);
    put(hint, live ? 'Click a wire to pull its plug, and again to push it back. Point at one to light its part.' : 'Loose wires. Nothing is connected until the engine is hidden.');
    if (!live) {
      for (const row of rows) {
        paint(row, { state: row.keyed ? 'keyed' : 'unknown', what: row.keyed ? row.name : '?', detail: `${row.name}: not connected.` }, false, false, '');
      }
      put(count, '34 wires');
      return;
    }
    const b = state.belief;
    const wires = state.truth ? state.truth.wires : null;
    let named = 0, pulledCount = 0;
    const tally = (row, view, pulled, verdict) => {
      if (view.what[0] !== '?') named += 1;
      if (pulled) pulledCount += 1;
      paint(row, view, pulled, true, verdict);
    };
    b.outputs.forEach((o, i) => tally(outs[i], outputRow(o, i), o.pulled, wires ? wires.out[i] : ''));
    b.analog.forEach((a, i) => tally(ans[i], analogRow(a, i), a.pulled, wires ? wires.an[i] : ''));
    b.digital.forEach((d, i) => tally(dins[i], digitalRow(d, i), d.pulled, wires ? wires.din[i] : ''));

    const h = state.human;
    const wb = b.parts.wideband;
    paint(keyed.wb, { state: 'keyed', what: 'Wideband sensor', wire: 'wideband', first: wb, shown: wb, side: state.live.lambda_ok ? `λ ${fixed(state.live.lambda, 2)}` : 'not ready', detail: `Wideband mixture sensor, on its own keyed plug. Certainty ${percent(wb)}.` }, h.pulled_wb, true, '');
    paint(keyed.knock0, { state: 'keyed', what: 'Knock sensor 1', detail: 'Knock sensor 1, on its own keyed plug.' }, h.pulled_knock[0], true, '');
    paint(keyed.knock1, { state: 'keyed', what: 'Knock sensor 2', detail: 'Knock sensor 2, on its own keyed plug.' }, h.pulled_knock[1], true, '');
    paint(keyed.crank, { state: 'keyed', what: 'Crank sensor', wire: 'crank', first: b.parts.crank, shown: b.parts.crank, detail: `Crank sensor, on its own keyed plug. Certainty of the wheel it reads: ${percent(b.parts.crank)}.` }, h.pulled_crank, true, '');
    pulledCount += Number(h.pulled_wb) + Number(h.pulled_knock[0]) + Number(h.pulled_knock[1]) + Number(h.pulled_crank);

    put(count, `${named} of 34 named${pulledCount ? ` · ${pulledCount} pulled` : ''}`);
  }

  return { update };
}
