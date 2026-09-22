// Number and word formatting shared by every panel, so the same quantity always reads the same way.

const GROUPED = new Intl.NumberFormat('en-GB', { maximumFractionDigits: 0 });

export const MISSING = '–';

/** A whole number, plain: 1340. For speeds and other readings. */
export function int(x) {
  return Number.isFinite(x) ? String(Math.round(x)).replace('-', '−') : MISSING;
}

/** A whole number with thousands separators: 346,215. For counts. */
export function count(x) {
  return Number.isFinite(x) ? GROUPED.format(Math.round(x)).replace('-', '−') : MISSING;
}

/** A number with a fixed count of decimals and a true minus sign. Never prints -0.0. */
export function fixed(x, decimals) {
  if (!Number.isFinite(x)) return MISSING;
  const s = x.toFixed(decimals);
  return Number(s) === 0 ? s.replace('-', '') : s.replace('-', '−');
}

/** Like `fixed`, but always signed: +1.5, −4.0, +0.0. */
export function signed(x, decimals) {
  if (!Number.isFinite(x)) return MISSING;
  const s = fixed(x, decimals);
  return s.startsWith('−') ? s : `+${s}`;
}

/** A 0..1 fraction as a percentage. */
export function percent(x, decimals = 0) {
  return Number.isFinite(x) ? `${fixed(x * 100, decimals)} %` : MISSING;
}

/** 1 -> "1st", 2 -> "2nd", 11 -> "11th". */
export function ordinal(n) {
  const tens = n % 100;
  if (tens >= 11 && tens <= 13) return `${n}th`;
  return `${n}${['th', 'st', 'nd', 'rd'][n % 10] || 'th'}`;
}

/** Bench seconds as a short clock reading: 59.8 s. */
export function seconds(t) {
  return Number.isFinite(t) ? `${fixed(t, 1)} s` : MISSING;
}
