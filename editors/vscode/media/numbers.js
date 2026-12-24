// How the panels write numbers. Free of the DOM, for the unit tests.

/** T2862: `v` with `decimals` decimals, without the sign of a number that reads zero (`0.00`, not `-0.00`). */
export function fixed(v, decimals) {
  const text = v.toFixed(decimals);
  return Number(text) === 0 ? (0).toFixed(decimals) : text;
}
