// T2845: AVL's root locus plot (plsubs.f PLROOT, as aplotmd.f PLEMAP draws
// it for the MODE menu's N and P) of every run case's eigenvalues: which
// roots it shows, its axis limits and its Hz axis, and the table of the
// cases' parameters above it (PLTPAR). Free of the DOM, so the unit tests
// compare it with AVL's own hardcopies (tests/data/plots).

import { axisAdjust } from "./trefftz.js";

const TPI = 6.2831853071795864769;

/** PLTPAR's columns: `[name, where the modes JSON has it, key]`, in AVL's order (avl.f's LPPAR). */
export const PARAMETERS = [
  ["alpha", "state", "alpha"],
  ["beta", "state", "beta"],
  ["CL", "parameters", "CL"],
  ["CDo", "parameters", "CDo"],
  ["bank", "parameters", "bank"],
  ["V", "state", "velocity"],
  ["rho", "parameters", "density"],
  ["R turn", "parameters", "turn_radius"],
  ["X cg", "parameters", "xcg"],
  ["Z cg", "parameters", "zcg"],
  ["mass", "state", "mass"],
];

/**
 * `AXISADJ2` (plutil.f): round limits for the range `min` to `max` with at
 * most twelve ticks: `{min, max, step}`.
 */
export function axisAdjust2(min, max) {
  const span = max - min === 0 ? 1 : max - min;
  const power = 10 ** Math.trunc(Math.log10(span));
  const step = ([0.1, 0.2, 0.5, 1].find((s) => 1 + Math.trunc(span / power / s) <= 12) ?? 1) * power;
  return { min: step * Math.floor(min / step), max: step * Math.ceil(max / step), step };
}

/**
 * The plot's cases from `result` (`volar modes --json`): each case's number,
 * PLTPAR's numbers (0 for one below 1e-8) and its roots, the modes with
 * `omega` of -1e-4 or more (a pair once): `{re, im, mode}`, `mode` its index
 * among the case's modes; T2867: `apart` tells it from others of its title
 * (from `apart`, by number: "beta 5"). A case whose numbers don't read is left out.
 */
export function rootCases(result, apart = {}) {
  const cases = Array.isArray(result?.cases) ? result.cases : [];
  return cases.flatMap((c) => {
    const modes = Array.isArray(c?.modes) ? c.modes : [];
    const roots = modes
      .map((m, mode) => ({ ...m, vector: undefined, mode }))
      .filter((m) => Number.isFinite(m.re) && Number.isFinite(m.im));
    if (roots.length === 0) {
      return [];
    }
    const parameters = PARAMETERS.map(([, part, key]) => {
      const v = c[part]?.[key];
      return typeof v === "number" ? (Math.abs(v) < 1e-8 ? 0 : v) : null;
    });
    return [{ case: c.case, apart: apart[c.case] ?? "", parameters, roots: roots.filter((r) => r.im >= -1e-4) }];
  });
}

/**
 * PLROOT's axes for `cases`: `x` (sigma) and `y` (omega) with round limits,
 * omega from 0, neither span under twice the other's step; null without a
 * root. A sigma of round-off doesn't open one more step.
 */
export function rootAxes(cases) {
  const roots = cases.flatMap((c) => c.roots);
  if (roots.length === 0) {
    return null;
  }
  const peak = roots.reduce((m, r) => Math.max(m, Math.abs(r.re), Math.abs(r.im)), 0);
  const res = roots.map((r) => (Math.abs(r.re) < 1e-9 * peak ? 0 : r.re));
  let x = axisAdjust(Math.min(...res), Math.max(...res));
  let y = axisAdjust(0, Math.max(...roots.map((r) => r.im)));
  if (x.max - x.min < 2 * y.step) {
    x = axisAdjust(x.max - 2 * y.step, x.max);
  }
  if (y.max - y.min < 2 * x.step) {
    y = axisAdjust(y.min, y.min + 2 * x.step);
  }
  return { x, y };
}

/** PLROOT's axis at the right, omega / 2 pi in cycles per unit of time, inside the axis `y`: `{min, max, step}`. */
export function hertzAxis(y) {
  const [low, high] = [y.min / TPI, y.max / TPI];
  let { min, max, step } = axisAdjust2(low, high);
  if (step > 0.49 * (max - min)) {
    step *= 0.5;
  }
  min += min < low ? step : 0;
  max -= max > high ? step : 0;
  return { min, max, step };
}

/** AVL's colour of run case `n` (avl.f's IRCOLOR: eight in turn), from 0. */
export const caseColour = (n) => (n - 1) % 8;

/** Whether AVL writes the case number beside each root: when the plot has more than one case. */
export const numbered = (cases) => cases.length > 1;
