// Small DOM helpers. The page is redrawn ten times a second from fresh server state, so
// every helper here writes to the document only when something has actually changed.

const SVG = 'http://www.w3.org/2000/svg';

export function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

/** Sets a node's text if it differs. */
export function put(node, text) {
  if (node.textContent !== text) node.textContent = text;
}

/** Sets an attribute if it differs. */
export function attr(node, name, value) {
  if (node.getAttribute(name) !== value) node.setAttribute(name, value);
}

/** Sets a CSS custom property if it differs. */
export function cssVar(node, name, value) {
  if (node.style.getPropertyValue(name) !== value) node.style.setProperty(name, value);
}

const PATHS = {
  tick: 'M2.5 6.6 5 9.1 9.8 3.4',
  cross: 'M3 3l6 6M9 3l-6 6',
  dash: 'M3.5 6h5',
};
const MARK_CLASS = { tick: 'mark-ok', cross: 'mark-bad', dash: 'mark-none' };
const MARK_WORDS = { tick: 'correct', cross: 'wrong', dash: 'not comparable' };

/** A 12 px tick, cross or dash, drawn as a path so no emoji or icon font is needed. */
export function mark(kind) {
  const svg = document.createElementNS(SVG, 'svg');
  svg.setAttribute('viewBox', '0 0 12 12');
  svg.setAttribute('class', `mark ${MARK_CLASS[kind]}`);
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', MARK_WORDS[kind]);
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', PATHS[kind]);
  path.setAttribute('fill', 'none');
  path.setAttribute('stroke', 'currentColor');
  path.setAttribute('stroke-width', '1.6');
  path.setAttribute('stroke-linecap', 'square');
  svg.appendChild(path);
  return svg;
}

/** A thin bar whose fill is set with `setBar`. */
export function bar() {
  const track = el('span', 'bar');
  track.appendChild(el('i'));
  return track;
}

export function setBar(track, value) {
  cssVar(track, '--v', Number.isFinite(value) ? Math.min(1, Math.max(0, value)).toFixed(3) : '0');
}

const lists = new WeakMap();

/**
 * Fills a <dl> with label and value rows: [label, value, className?]. A row of [null] draws a rule.
 * The rows are built once and only their values are touched after that.
 */
export function facts(dl, rows) {
  let made = lists.get(dl);
  if (!made || made.length !== rows.length || made.some((m, i) => m.label !== rows[i][0])) {
    dl.textContent = '';
    made = rows.map(([label]) => {
      if (label === null) {
        dl.appendChild(el('div', 'rule'));
        return { label, dd: null };
      }
      dl.appendChild(el('dt', '', label));
      const dd = dl.appendChild(el('dd'));
      return { label, dd };
    });
    lists.set(dl, made);
  }
  for (let i = 0; i < rows.length; i += 1) {
    const { dd } = made[i];
    if (!dd) continue;
    put(dd, rows[i][1]);
    const cls = rows[i][2] || '';
    if (dd.className !== cls) dd.className = cls;
  }
}
