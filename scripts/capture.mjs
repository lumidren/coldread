// Captures the README images from the real page, running against the real demo server.
// No dependencies: Node 24 and an installed Chrome. Nothing is staged: the script does what a
// visitor would do (invent an engine, hide it, crank, press the pedal) and photographs the page.
//
//   node scripts/capture.mjs                    writes docs/img/fog.jpg and docs/img/hero.jpg
//   node scripts/capture.mjs --chrome <path>    use another Chrome or Chromium
//
// fog.jpg   the moment the cylinder count has just been learned: block and pistons solid,
//           coils and injectors still fog. The bench clock is paused for the photograph.
// hero.jpg  running on the futures engine with the pedal at 25 %.
//
// If headless Chrome cannot give the page WebGL2 the script says so and writes nothing.

import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const WIDTH = 1600;
const HEIGHT = 1000;
const DESIGN = { layout: 'inline4', cyl_cc: 500, shuffle: true, seed: 7 };
const CHROME_PATHS = [
  'C:/Program Files/Google/Chrome/Application/chrome.exe',
  'C:/Program Files (x86)/Google/Chrome/Application/chrome.exe',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
];

const args = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(name);
  return i >= 0 ? args[i + 1] : undefined;
};
const sleep = (ms) => new Promise((done) => setTimeout(done, ms));

function freePort() {
  return new Promise((done, fail) => {
    const probe = createServer();
    probe.once('error', fail);
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address();
      probe.close(() => done(port));
    });
  });
}

/** Stops a child we started and waits until it has gone. */
function stop(child) {
  return new Promise((done) => {
    if (!child || child.exitCode !== null) return done();
    child.once('exit', done);
    child.kill();
  });
}

async function until(what, test, { timeout = 60000, every = 25 } = {}) {
  const began = Date.now();
  for (;;) {
    const value = await test();
    if (value) return value;
    if (Date.now() - began > timeout) throw new Error(`Timed out waiting for ${what}`);
    await sleep(every);
  }
}

// ---- the demo server ----

async function startServer() {
  const exe = [join(ROOT, 'target/release/coldread-app.exe'), join(ROOT, 'target/release/coldread-app')].find(existsSync);
  if (!exe) throw new Error('target/release/coldread-app is not built. Build it first: cargo build --offline --release -p coldread-app');
  const port = await freePort();
  const child = spawn(exe, ['--port', String(port)], { cwd: ROOT, stdio: 'ignore' });
  const base = `http://127.0.0.1:${port}`;
  const get = (path) => fetch(base + path).then((r) => r.json());
  const post = (path, body = {}) => fetch(base + path, { method: 'POST', body: JSON.stringify(body) }).then((r) => r.json());
  await until('the demo server', () => get('/api/state').catch(() => null), { timeout: 10000, every: 100 });
  return { child, base, get, post };
}

// ---- headless Chrome over the DevTools protocol ----

async function startChrome(chromePath, profile, extra) {
  const port = await freePort();
  const child = spawn(chromePath, [
    '--headless=new', '--hide-scrollbars', '--mute-audio', '--no-first-run', '--no-default-browser-check',
    '--ignore-gpu-blocklist', `--window-size=${WIDTH},${HEIGHT}`, `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`,
    ...extra, 'about:blank',
  ], { stdio: 'ignore' });
  const target = await until('Chrome', async () => {
    try {
      return (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find((t) => t.type === 'page');
    } catch {
      return null; // still starting
    }
  }, { timeout: 20000, every: 150 });

  const ws = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((done, fail) => {
    ws.addEventListener('open', done);
    ws.addEventListener('error', fail);
  });
  let seq = 0;
  const waiting = new Map();
  const problems = [];
  ws.addEventListener('message', (event) => {
    const msg = JSON.parse(event.data);
    if (msg.id && waiting.has(msg.id)) {
      waiting.get(msg.id)(msg.result ?? {});
      waiting.delete(msg.id);
    } else if (msg.method === 'Runtime.exceptionThrown') {
      problems.push(`exception: ${msg.params.exceptionDetails.exception?.description ?? msg.params.exceptionDetails.text}`);
    } else if (msg.method === 'Runtime.consoleAPICalled' && ['error', 'warning', 'assert'].includes(msg.params.type)) {
      problems.push(`console.${msg.params.type}: ${msg.params.args.map((a) => a.value ?? a.description).join(' ')}`);
    } else if (msg.method === 'Log.entryAdded' && ['error', 'warning'].includes(msg.params.entry.level)) {
      problems.push(`${msg.params.entry.level}: ${msg.params.entry.text} ${msg.params.entry.url ?? ''}`);
    }
  });
  const send = (method, params = {}) => new Promise((done) => {
    seq += 1;
    waiting.set(seq, done);
    ws.send(JSON.stringify({ id: seq, method, params }));
  });
  const evaluate = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true })).result?.value;
  const close = async () => {
    send('Browser.close'); // a clean exit lets go of the profile folder
    await Promise.race([new Promise((done) => child.once('exit', done)), sleep(3000)]);
    ws.close();
    await stop(child);
  };
  await send('Page.enable');
  await send('Runtime.enable');
  await send('Log.enable');
  await send('Emulation.setDeviceMetricsOverride', { width: WIDTH, height: HEIGHT, deviceScaleFactor: 1, mobile: false });
  return { send, evaluate, close, problems };
}

async function openPage(chromePath, profile, url) {
  // First with whatever GPU Chrome picks. If the page gets no WebGL2, once more with the software renderer.
  for (const extra of [[], ['--use-angle=swiftshader', '--enable-unsafe-swiftshader']]) {
    const chrome = await startChrome(chromePath, `${profile}${extra.length ? '-soft' : ''}`, extra);
    await chrome.send('Page.navigate', { url });
    await until('the page', () => chrome.evaluate("document.readyState === 'complete' && document.documentElement.dataset.view !== undefined"), { timeout: 20000, every: 100 });
    if ((await chrome.evaluate('document.documentElement.dataset.view')) === 'webgl2') {
      const renderer = await chrome.evaluate("(() => { const gl = document.createElement('canvas').getContext('webgl2'); const d = gl && gl.getExtension('WEBGL_debug_renderer_info'); return d ? gl.getParameter(d.UNMASKED_RENDERER_WEBGL) : 'unknown renderer'; })()");
      console.log(`WebGL2 is up in headless Chrome: ${renderer}`);
      return chrome;
    }
    await chrome.close();
  }
  return null;
}

async function shoot(chrome, file) {
  const shot = await chrome.send('Page.captureScreenshot', { format: 'jpeg', quality: 90 });
  if (!shot.data) throw new Error(`Chrome returned no image for ${file}`);
  writeFileSync(file, Buffer.from(shot.data, 'base64'));
  console.log(`wrote ${file}`);
}

// ---- the run ----

const chromePath = flag('--chrome') ?? CHROME_PATHS.find(existsSync);
if (!chromePath) throw new Error('No Chrome found. Pass one with --chrome <path>.');
const outDir = join(ROOT, 'docs/img');
mkdirSync(outDir, { recursive: true });
const profile = mkdtempSync(join(tmpdir(), 'coldread-capture-'));

let server = null;
let chrome = null;
let failed = false;
try {
  server = await startServer();
  const { get, post } = server;
  chrome = await openPage(chromePath, profile, `${server.base}/?still=1`);
  if (!chrome) throw new Error('Headless Chrome on this machine gives the page no WebGL2, with the GPU or with the software renderer. No image was written.');

  await post('/api/reset');
  const design = await post('/api/design', DESIGN);
  console.log(`invented: ${design.layout}, ${design.cyl_cc} cc a cylinder, wheel ${design.wheel_slots}-${design.wheel_missing}, shuffle ${design.shuffle}, seed ${design.seed}`);
  await post('/api/speed', { x: 4 });
  await post('/api/hide');
  await until('the wires to be felt', async () => (await get('/api/state')).phase === 'WaitCrank');
  await post('/api/crank', { on: true });

  // The earlier moment: the cylinder count is new and the coils and injectors are still fog.
  let state = await until('the engine to be met', async () => {
    const s = await get('/api/state');
    if (s.phase === 'Refused') throw new Error(`The ECU refused: ${s.refusal.words}`);
    return s.phase === 'Phasing' || s.phase === 'FirstFire' ? s : null;
  });
  await post('/api/speed', { x: 0 });
  await sleep(3200); // the page eases each part towards its certainty; let it arrive
  state = await get('/api/state');
  console.log(`fog: phase ${state.phase}, ${state.belief.cylinders.n} cylinders believed, block ${state.belief.parts.block}, coils ${JSON.stringify(state.belief.parts.coils)}`);
  await shoot(chrome, join(outDir, 'fog.jpg'));
  await post('/api/speed', { x: 4 });

  state = await until('the futures engine', async () => {
    const s = await get('/api/state');
    if (s.phase === 'Refused') throw new Error(`The ECU refused: ${s.refusal.words}`);
    return s.futures.active && s.confirmed ? s : null;
  }, { timeout: 90000 });
  await post('/api/pedal', { v: 0.25 });
  await sleep(4000);
  state = await get('/api/state');
  console.log(`hero: phase ${state.phase}, mode ${state.mode}, ${Math.round(state.live.rpm)} rpm, ${state.futures.candidates?.length ?? 0} futures in the latest decision, spark ${state.futures.seq}`);
  await shoot(chrome, join(outDir, 'hero.jpg'));

  if (chrome.problems.length > 0) {
    failed = true;
    console.error(`The page reported ${chrome.problems.length} console problem(s):`);
    for (const line of chrome.problems) console.error(`  ${line}`);
  } else {
    console.log('The page reported no console errors or warnings.');
  }
} catch (err) {
  failed = true;
  console.error(err.message);
} finally {
  if (chrome) await chrome.close();
  if (server) await stop(server.child);
  // Chrome lets go of its profile folder a moment after it exits. Leaving it behind is harmless.
  for (const dir of [profile, `${profile}-soft`]) {
    try {
      rmSync(dir, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
    } catch {
      console.warn(`could not remove the temporary Chrome profile ${dir}`);
    }
  }
}
process.exitCode = failed ? 1 : 0;
