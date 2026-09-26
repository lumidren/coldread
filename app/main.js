// COLDREAD demo page: the controller. It polls the local server ten times a second and hands
// each fresh state to the panels. Nothing on the page is scripted. If a label, number or
// certainty is on screen, it came out of /api/state, /api/trace or /api/blackbox.
//
// URL flag: ?still=1 stops the slow orbit of the engine view, so screen captures repeat.

import { api } from './api.js';
import { attr, cssVar, put } from './dom.js';
import { fixed, seconds } from './format.js';
import { createFan } from './fan.js';
import { createLoom } from './loom.js';
import { createPanels } from './panels.js';
import { createScene } from './scene.js';
import { createTrace } from './trace.js';

const POLL_MS = 100;
const TRACE_MS = 250;
const RETRY_MS = 1000;

const LAYOUT_WORDS = {
  single: 'Single',
  twin360: 'Parallel twin, 360°',
  twin180: 'Parallel twin, 180°',
  vtwin90: 'V-twin, 90°',
  vtwin45: 'V-twin, 45°',
  triple: 'Triple',
  inline4: 'Inline four',
  crossplane4: 'Cross-plane four',
  inline5: 'Inline five',
  inline6: 'Inline six',
  v6odd: 'V6, odd firing',
  v8: 'V8',
};

// Phases in which the starter button does something.
const CRANKABLE = new Set(['WaitCrank', 'Turning', 'Phasing', 'FirstFire', 'Starting', 'Stopped']);

const $ = (id) => document.getElementById(id);
const flags = new URLSearchParams(window.location.search);

const scene = createScene($('engine'), $('tags'), { still: flags.has('still') });
if (!scene) {
  $('no-gl').hidden = false;
  $('engine').hidden = true;
}
// Lets a script that photographs the page check the engine view is really running.
document.documentElement.dataset.view = scene ? 'webgl2' : 'none';
const loom = createLoom({
  onPull: (kind, index, pulled) => act(api.pull(kind, index, pulled)),
  onPoint: (wire) => scene && scene.setHighlight(wire),
});
const fan = createFan();
const panels = createPanels();
const trace = createTrace($('trace'), $('trace-status'));

let state = null; // the last /api/state reply
let design = null; // the engine as invented, from the server
let online = false;
let tried = false; // at least one request has come back or failed
let answered = false; // the server has answered at least once
let polling = false;
let pollTimer = 0;
let traceSince = -1;
let traceBusy = false;
let lastBenchT = 0;
let knownSpeed = null; // the bench clock speed, once the server or the visitor has told us
let wantReveal = false; // REVEAL was pressed here: scroll to the table when it arrives
let pedalTouched = 0;
let pedalTimer = 0;

// ---- the design form ----

const form = $('design');

function layoutWords(name) {
  return LAYOUT_WORDS[name] ?? name;
}

/** Shows the design the server holds. A field being typed in is left alone unless `force` names it. */
function showDesign(d, force) {
  design = d;
  const select = $('d-layout');
  if (select.options.length !== d.layouts.length) {
    select.textContent = '';
    for (const name of d.layouts) select.add(new Option(layoutWords(name), name));
  }
  for (const input of form.elements) {
    if (!input.name || (input === document.activeElement && input.name !== force)) continue;
    if (input.type === 'checkbox') input.checked = Boolean(d[input.name]);
    else if (input.value !== String(d[input.name])) input.value = String(d[input.name]);
  }
  $('d-seed').disabled = !d.shuffle;
  put($('design-chip'), `You hid: ${layoutWords(d.layout)} · ${fixed(d.cyl_cc, 0)} cc · wheel ${d.wheel_slots}−${d.wheel_missing}${d.shuffle ? ` · wires shuffled, seed ${d.seed}` : ''}`);
}

function sendDesign(patch, name) {
  api.design(patch)
    .then((d) => {
      if (d.ok === false) put($('design-note'), d.error);
      else {
        put($('design-note'), '');
        showDesign(d, name);
      }
    })
    .catch(() => put($('design-note'), 'Server not reachable. The change was not saved.'));
}

form.addEventListener('submit', (e) => e.preventDefault());
form.addEventListener('change', (e) => {
  const input = e.target;
  if (!input.name) return;
  if (input.type === 'checkbox') sendDesign({ [input.name]: input.checked }, input.name);
  else if (input.name === 'layout') sendDesign({ layout: input.value }, input.name);
  else if (input.value.trim() === '' || !Number.isFinite(Number(input.value))) showDesign(design, input.name);
  else sendDesign({ [input.name]: Number(input.value) }, input.name);
});

// ---- bench controls ----

const pedal = $('pedal');
const speedButtons = [...document.querySelectorAll('[data-speed]')];

/** Runs a bench action, then polls at once so the page answers the click without a wait. */
function act(request) {
  request.then(pollNow).catch(() => setOnline(false));
}

$('btn-hide').addEventListener('click', () => act(api.hide()));
$('btn-reset').addEventListener('click', () => act(api.reset()));
$('btn-reveal').addEventListener('click', () => {
  wantReveal = true;
  act(api.reveal());
});
$('faults').addEventListener('click', (e) => {
  const key = e.target.dataset && e.target.dataset.fault;
  if (key) act(api.wear(key));
});
$('btn-crank').addEventListener('click', () => act(api.crank(!(state && state.human.cranking))));
$('btn-gear').addEventListener('click', () => act(api.gear(!(state && state.human.gear))));
for (const button of speedButtons) {
  button.addEventListener('click', () => {
    const x = Number(button.dataset.speed);
    act(api.speed(x).then(() => {
      knownSpeed = x;
      paintControls();
    }));
  });
}

function paintPedal(value) {
  cssVar(pedal, '--fill', `${value}%`);
  put($('pedal-out'), `${value} %`);
}

pedal.addEventListener('input', () => {
  pedalTouched = performance.now();
  paintPedal(Number(pedal.value));
  if (pedalTimer) return;
  pedalTimer = setTimeout(() => {
    pedalTimer = 0;
    api.pedal(Number(pedal.value) / 100).catch(() => {});
  }, 60);
});

function paintControls() {
  const hidden = Boolean(state && state.hidden);
  const phase = hidden ? state.phase : '';
  const cranking = hidden && state.human.cranking;
  const crank = $('btn-crank');

  $('btn-hide').disabled = !online || hidden || !answered;
  crank.disabled = !online || !hidden || !CRANKABLE.has(phase);
  attr(crank, 'aria-pressed', String(cranking));
  put(crank, cranking ? 'Cranking' : 'Crank');
  attr(crank, 'title', phase === 'Electrical' ? 'The ECU is still feeling the wires.' : cranking ? 'Click to let go of the key. It also lets go by itself once the engine carries itself.' : 'Hold the starter. It lets go by itself.');

  pedal.disabled = !online || !hidden;
  if (hidden && performance.now() - pedalTouched > 700) {
    const value = Math.round(state.human.pedal * 100);
    if (Number(pedal.value) !== value) pedal.value = String(value);
    paintPedal(value);
  } else if (!hidden) {
    pedal.value = '0';
    paintPedal(0);
  }

  const gear = $('btn-gear');
  gear.disabled = !online || !hidden;
  attr(gear, 'aria-pressed', String(hidden && state.human.gear));

  if (hidden) knownSpeed = state.speed;
  for (const button of speedButtons) {
    button.disabled = !online;
    attr(button, 'aria-pressed', String(knownSpeed !== null && Number(button.dataset.speed) === knownSpeed));
  }

  const revealed = hidden && state.revealed;
  $('btn-reveal').disabled = !online || !hidden || revealed;
  put($('btn-reveal'), revealed ? 'Revealed' : 'Reveal');
  $('btn-reset').disabled = !online || !hidden;
}

// ---- words over the engine view ----

function paintStage() {
  const hidden = Boolean(state && state.hidden);
  const refusal = $('refusal');
  let headline, subline = '', caption = '', motion = '';

  if (!answered) {
    const down = tried && !online;
    headline = down ? 'Server not reachable' : 'Waiting for the server';
    subline = down ? 'Start the demo server, then leave this page open. It keeps trying.' : '';
  } else if (!hidden) {
    headline = 'Nothing to believe yet';
    subline = 'The engine is still yours. Hide it and the ECU starts from nothing: no maps, no setup, no wiring diagram.';
  } else {
    const step = state.steps.find((s) => s.state === 'active' || s.state === 'refused');
    headline = step ? step.name : state.phase;
    for (let i = state.log.length - 1; i >= 0; i -= 1) {
      if (!state.log[i].text.startsWith('[bench]')) {
        subline = state.log[i].text;
        break;
      }
    }
    const view = scene ? scene.status() : null;
    const known = state.belief.cylinders.known && state.belief.cylinders.n > 0;
    caption = known ? 'Drawn in firing order: the ECU cannot see the block’s shape.' : 'No cylinder count yet. Where the engine will be, the ECU has only haze.';
    if (state.speed === 0) motion = 'Bench clock paused.';
    else if (!view || !view.angleKnown) motion = 'Crank position not known.';
    else if (view.slow > 1.15) motion = `Crank drawn ${fixed(view.slow, view.slow < 10 ? 1 : 0)} times slower than it turns.`;
    else motion = 'Crank drawn at bench speed.';
  }

  put($('headline'), headline);
  put($('subline'), state && state.phase === 'Refused' ? '' : subline);
  put($('caption'), caption);
  put($('motion-note'), motion);

  const refused = hidden && state.phase === 'Refused';
  refusal.hidden = !refused;
  if (refused) {
    put($('refusal-words'), state.refusal.words);
    put($('refusal-code'), `Reason code ${state.refusal.code}. Reset to try another engine.`);
  }

  const clock = $('bench-clock');
  clock.hidden = !hidden;
  if (hidden) put(clock, `bench time ${seconds(state.t)}`);
  $('design-chip').hidden = !hidden || !design;
}

// ---- the polling loops ----

function setOnline(on) {
  online = on;
  tried = true;
  const link = $('link');
  put(link, on ? 'Server live' : 'Server not reachable. Retrying.');
  link.classList.toggle('is-down', !on);
  document.body.classList.toggle('is-offline', !on);
  if (!on) {
    paintControls();
    paintStage();
  }
}

function onState(next) {
  const wasHidden = Boolean(state && state.hidden);
  if (next.hidden && (!wasHidden || next.t < lastBenchT - 0.2)) {
    // A new engine has just been hidden: start the chart afresh and fetch what was hidden.
    trace.reset();
    traceSince = -1;
    api.design().then((d) => showDesign(d)).catch(() => {});
  }
  if (!next.hidden) {
    showDesign(next.design);
    if (wasHidden) trace.reset();
    wantReveal = false;
  }
  lastBenchT = next.hidden ? next.t : 0;
  state = next;
  answered = true;

  if (scene) scene.update(next);
  loom.update(next);
  panels.update(next);
  fan.update(next);
  $('instruments').hidden = !next.hidden;
  paintControls();
  paintStage();

  if (wantReveal && next.truth) {
    wantReveal = false;
    const calm = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    $('reveal').scrollIntoView({ behavior: calm ? 'auto' : 'smooth', block: 'start' });
  }
}

async function poll() {
  if (polling) return;
  polling = true;
  clearTimeout(pollTimer);
  const began = performance.now();
  let next = null;
  try {
    next = await api.state();
  } catch {
    setOnline(false);
  }
  polling = false;
  if (next) {
    setOnline(true);
    onState(next);
  }
  pollTimer = setTimeout(poll, next ? Math.max(15, POLL_MS - (performance.now() - began)) : RETRY_MS);
}

function pollNow() {
  clearTimeout(pollTimer);
  poll();
}

async function pollTrace() {
  if (traceBusy || !online || !state || !state.hidden) return;
  traceBusy = true;
  const asked = traceSince;
  try {
    const data = await api.trace(asked);
    // If a new engine was hidden while we waited, these samples belong to the old one.
    if (asked === traceSince && state && state.hidden) traceSince = trace.append(data);
  } catch {
    // The state poll reports a lost server; the chart just waits.
  }
  traceBusy = false;
}

put($('link'), 'Connecting');
paintControls();
paintStage();
loom.update(null);
panels.update(null);
fan.update(null);
poll();
setInterval(pollTrace, TRACE_MS);
