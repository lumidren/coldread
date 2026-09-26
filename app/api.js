// The demo server's API as plain functions. Each one resolves to the parsed JSON reply,
// or rejects if the server cannot be reached in time. See API.md for every field.

const TIMEOUT_MS = 3000;

async function call(path, body) {
  const ctrl = new AbortController();
  const timer = setTimeout(() => ctrl.abort(), TIMEOUT_MS);
  try {
    const res = await fetch(path, {
      method: body === undefined ? 'GET' : 'POST',
      body: body === undefined ? undefined : JSON.stringify(body),
      cache: 'no-store',
      signal: ctrl.signal,
    });
    if (!res.ok) throw new Error(`${path} answered ${res.status}`);
    return await res.json();
  } finally {
    clearTimeout(timer);
  }
}

export const api = {
  state: () => call('/api/state'),
  /** Samples newer than bench time `since`. */
  trace: (since) => call(`/api/trace?since=${since}`),
  /** One spark decision from the black box. Leave `seq` out for the newest. */
  blackbox: (seq) => call(seq === undefined ? '/api/blackbox' : `/api/blackbox?seq=${seq}`),
  design: (patch) => call('/api/design', patch),
  hide: () => call('/api/hide', {}),
  reset: () => call('/api/reset', {}),
  reveal: () => call('/api/reveal', {}),
  crank: (on) => call('/api/crank', { on }),
  pedal: (v) => call('/api/pedal', { v }),
  gear: (on) => call('/api/gear', { on }),
  /** Set off a fault that grows over a minute of bench time. */
  wear: (fault) => call('/api/wear', { fault }),
  speed: (x) => call('/api/speed', { x }),
  /** kind: an, din, out, wb, knock or crank. */
  pull: (kind, index, pulled) => call('/api/pull', { kind, index, pulled }),
};
