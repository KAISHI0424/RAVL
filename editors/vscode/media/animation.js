// T1640, T2858: a mode's motion, as MODE's `X` animates it (aplotmd.f's
// PLOTMD): the eigenvector scaled so that its largest part is half of its
// reference (EVNORM), its real part at each time (EVREAL) added to the run
// case's steady motion, and the airplane turned and moved by it (TETRAN,
// PLOTMODE). No three.js and no DOM here, so that Node's test runner compares
// it with the frames AVL drew (src/unit-test/animation.test.ts).
//
// Coordinates and lengths are the .avl file's (x aft, y right, z up), angles
// radians, unless said otherwise.

import { chordLines, partKey } from "./geometry-items.js";
import { fixed } from "./numbers.js";

const DEG = Math.PI / 180;
const STATES = ["u", "w", "q", "the", "v", "p", "r", "phi", "x", "y", "z", "psi"];

/** EVNORM's EFRAC: how much of its reference the mode's largest part is at scale 1. */
const LARGEST = 0.5;

/** PLOTMD's DTIMED: the seconds a step moves on, times the speed. */
export const STEP = 0.025;

/** PLOTMD's SCALEF: what one step of the speed or of the scale multiplies it by. */
export const FACTOR = 1.25;

/** How long a period of the mode takes on the screen at first, seconds. */
export const PERIOD_SHOWN = 2;

const numbers = (values, n) => Array.isArray(values) && values.length === n && values.every(Number.isFinite);

/**
 * Mode `number` (from 0) of `run`, a run case of `volar modes --json`, ready
 * to animate; null for a run case without it or without its steady motion
 * (an older `volar`). The phase of an eigenvector is free: this one's
 * largest part is all in its real part at time 0.
 */
export function animationOf(run, number) {
  const mode = run?.modes?.[number];
  const { motion, state } = run ?? {};
  const parts = new Map((Array.isArray(mode?.vector) ? mode.vector : []).map((c) => [c.state, [c.re, c.im]]));
  if (
    !STATES.every((s) => numbers(parts.get(s), 2)) ||
    !numbers([mode.re, mode.im, state?.alpha, state?.beta, state?.velocity], 5) ||
    !numbers([motion?.Cref, motion?.Bref, motion?.Lunit], 3) ||
    ![motion.attitude, motion.rates, motion.xyz_cg].every((v) => numbers(v, 3))
  ) {
    return null;
  }
  const { Cref, Bref, Lunit } = motion;
  const [length, velocity] = [Bref * Lunit, state.velocity];
  const reference = (s) =>
    "xyz".includes(s) ? length : "uvw".includes(s) ? velocity : "pqr".includes(s) ? velocity / length : 0.5;
  const sizes = STATES.map((s) => Math.hypot(...parts.get(s)) / reference(s));
  const largest = Math.max(...sizes);
  if (!Number.isFinite(largest)) {
    return null;
  }
  // The first of parts as large but for round-off, whatever the math library.
  const first = parts.get(STATES[sizes.findIndex((s) => s >= largest * (1 - 1e-9))]);
  const size = Math.hypot(...first);
  const turn = size === 0 ? [1, 0] : [first[0] / size, -first[1] / size];
  const factor = largest === 0 ? 1 : LARGEST / largest;
  const vector = Object.fromEntries(
    STATES.map((s) => {
      const [re, im] = parts.get(s);
      return [s, [factor * (re * turn[0] - im * turn[1]), factor * (re * turn[1] + im * turn[0])]];
    }),
  );
  const [alpha, beta] = [state.alpha * DEG, state.beta * DEG];
  return {
    case: run.case,
    mode: number,
    name: mode.name,
    sigma: mode.re,
    omega: mode.im,
    vector,
    velocity,
    span: length,
    unit: Lunit,
    about: motion.xyz_cg,
    attitude: motion.attitude.map((a) => a * DEG),
    // VINFAB, and WROT.
    wind: [Math.cos(alpha) * Math.cos(beta), -Math.sin(beta), Math.sin(alpha) * Math.cos(beta)],
    rates: motion.rates.map((r, k) => (2 * r) / (k === 1 ? Cref : Bref)),
  };
}

/** The matrix `R` with d(phi, theta, psi) = `R` d(p, q, r) (autil.f's RATEKI3). */
function rateMatrix([phi, theta]) {
  const [c1, c2, s1, t2] = [Math.cos(phi), Math.cos(theta), Math.sin(phi), Math.tan(theta)];
  return [
    [-1, s1 * t2, -c1 * t2],
    [0, c1, s1],
    [0, s1 / c2, -c1 / c2],
  ];
}

/** The matrix that turns the airplane by bank, elevation and heading (autil.f's ROTENS3). */
export function attitudeMatrix(angles) {
  const [c1, c2, c3] = angles.map(Math.cos);
  const [s1, s2, s3] = angles.map(Math.sin);
  return [
    [c2 * c3, -s1 * s2 * c3 + c1 * s3, c1 * s2 * c3 + s1 * s3],
    [-c2 * s3, s1 * s2 * s3 + c1 * c3, -c1 * s2 * s3 + s1 * c3],
    [-s2, -s1 * c2, c1 * c2],
  ];
}

const times = (matrix, v) => matrix.map((row) => row[0] * v[0] + row[1] * v[1] + row[2] * v[2]);

/** The steady motion at time 0: at the file's place, in the run case's attitude. */
export function atStart({ attitude }) {
  return { time: 0, position: [0, 0, 0], angles: [...attitude] };
}

/**
 * The steady motion `at` after `dt` more seconds (fewer, below 0). A camera
 * that follows the airplane sees it stand still; without `follows` it flies
 * on with its velocity and rates, by PLOTMD's midpoint steps.
 */
export function advanced(animation, at, dt, follows) {
  const time = at.time + dt;
  if (follows) {
    return { ...at, time };
  }
  const { rates, velocity, unit, wind } = animation;
  const whole = (Math.abs(dt) * velocity) / unit;
  const steps = Math.max(1, Math.trunc((Math.max(...rates.map(Math.abs)) * whole) / 0.02));
  const h = (Math.sign(dt) * whole) / steps;
  let [position, angles] = [at.position, at.angles];
  for (let n = 0; n < steps; n++) {
    const change = times(rateMatrix(angles), rates).map((r) => h * r);
    const after = times(rateMatrix(angles.map((a, k) => a + change[k])), rates);
    const middle = angles.map((a, k) => a + 0.25 * (change[k] + h * after[k]));
    const along = times(attitudeMatrix(middle), wind);
    const turning = times(rateMatrix(middle), rates);
    position = position.map((p, k) => p - h * along[k]);
    angles = angles.map((a, k) => a + h * turning[k]);
  }
  return { time, position, angles };
}

/** The mode's part of the motion at `time`, `scale` times as large as EVNORM's (below 0: the other way), per state. */
export function perturbation({ vector, sigma, omega }, time, scale = 1) {
  const grown = Math.exp(sigma * time) * scale;
  const [c, s] = [grown * Math.cos(omega * time), grown * Math.sin(omega * time)];
  return Object.fromEntries(Object.entries(vector).map(([state, [re, im]]) => [state, c * re - s * im]));
}

/**
 * The airplane in the steady motion `at` with the mode added: its place and
 * angles, and its speed (over the run case's), alpha and beta.
 */
export function posed(animation, at, scale = 1) {
  const e = perturbation(animation, at.time, scale);
  const moved = [e.x, e.y, e.z].map((d) => d / animation.unit);
  const wind = [e.u, e.v, e.w].map((d, k) => animation.wind[k] - d / animation.velocity);
  return {
    position: at.position.map((p, k) => p + moved[k]),
    angles: [e.phi, e.the, e.psi].map((d, k) => at.angles[k] + d),
    speed: Math.hypot(...wind),
    alpha: Math.atan2(wind[2], wind[0]),
    beta: Math.atan2(-wind[1], Math.hypot(wind[0], wind[2])),
  };
}

/** The movement of the airplane's points to `pose`, turned about `about`: `(point) => point` (aplotmd.f's TETRAN). */
export function movement({ position, angles }, about) {
  const matrix = attitudeMatrix(angles);
  return (point) =>
    times(
      matrix,
      about.map((o, k) => point[k] - o),
    ).map((p, k) => p + about[k] + position[k]);
}

/** `movement` as the 16 numbers, column by column, of a three.js Matrix4. */
export function movementMatrix(pose, about) {
  const m = attitudeMatrix(pose.angles);
  const [x, y, z] = movement(pose, about)([0, 0, 0]);
  return [m[0][0], m[1][0], m[2][0], 0, m[0][1], m[1][1], m[2][1], 0, m[0][2], m[1][2], m[2][2], 0, x, y, z, 1];
}

/**
 * How far the animation plays before it starts again, seconds of the
 * airplane's time: until the mode has died down to a fiftieth or grown to
 * four times its size, but one to five periods of an oscillation.
 */
export function lasting({ sigma, omega }) {
  const change = sigma < 0 ? Math.log(50) / -sigma : sigma > 0 ? Math.log(4) / sigma : Infinity;
  if (omega === 0) {
    return Number.isFinite(change) ? change : 1;
  }
  const period = (2 * Math.PI) / Math.abs(omega);
  return Math.min(5 * period, Math.max(period, change));
}

/** T2866: AVL's DTMOVIE and TMOVIE (its T menu's output-frame time step and maximum movie time), seconds. */
const [FRAME_TIME, LONGEST] = [0.05, 10];

/**
 * T2866: the frames of one period (all of a motion that isn't an
 * oscillation) at `speed`: how many, AVL's time step apart on the screen and
 * at most its longest movie, and the airplane's seconds between two. The
 * step is rounded so that the frame after the last is the period's end: a
 * steady oscillation's frames can play in a loop.
 */
export function framesOf(animation, speed) {
  const { omega } = animation;
  const time = omega === 0 ? lasting(animation) : (2 * Math.PI) / Math.abs(omega);
  const count = Math.min(Math.round(LONGEST / FRAME_TIME), Math.max(2, Math.round(time / speed / FRAME_TIME)));
  return { count, step: time / count };
}

/** The speed at first (1 is real time): a period, or all of a motion that isn't an oscillation, in PERIOD_SHOWN. */
export function firstSpeed(animation) {
  const { omega } = animation;
  return (omega === 0 ? lasting(animation) : (2 * Math.PI) / Math.abs(omega)) / PERIOD_SHOWN;
}

/** `factor` a step of FACTOR up or down; it doesn't pass 1, real time or AVL's size, without stopping there. */
export function stepped(factor, up) {
  const next = up ? factor * FACTOR : factor / FACTOR;
  const passes = (factor - 1) * (next - 1) < 0;
  return passes || Math.abs(next - 1) < 0.01 ? 1 : next;
}

/**
 * What AVL writes beside the frame, as `[symbol, value, digits, unit]`: the
 * mode's frequency and damping ratio, the time and phase, the airplane's
 * place, angles (degrees), speed, alpha and beta. `units`: the mass file's
 * `{length, time, velocity}`.
 */
export function readouts(animation, at, pose, units) {
  const { sigma, omega, span, unit, velocity } = animation;
  const place = pose.position.map((p) => p * unit);
  // To three digits of the span and of the run case's speed.
  const digits = (size) => (size > 0 ? Math.min(6, Math.max(0, 2 - Math.floor(Math.log10(size)))) : 2);
  return [
    ["f", omega / (2 * Math.PI), 4, ` cycles/${units.time}`],
    ["ζ", sigma === 0 ? 0 : -sigma / Math.hypot(sigma, omega), 4, ""],
    ["t", at.time, 2, ` ${units.time}`],
    ["ωt", (omega * at.time) / DEG, 0, "°"],
    ...["x", "y", "z"].map((name, k) => [name, place[k], digits(span), ` ${units.length}`]),
    ...["φ", "θ", "ψ"].map((name, k) => [name, pose.angles[k] / DEG, 1, "°"]),
    ["V", pose.speed * velocity, digits(velocity), ` ${units.velocity}`],
    ["α", pose.alpha / DEG, 2, "°"],
    ["β", pose.beta / DEG, 2, "°"],
  ].map(([symbol, value, places, after]) => ({ symbol, value, text: `${fixed(value, places)}${after}` }));
}

/**
 * The lines PLOTMODE draws of the airplane but for the parts `hidden`:
 * `outline`, the surfaces' edges and the bodies' hoops, and `inner`, the
 * strips' chord lines and the bodies' axes.
 */
export function airplaneLines(geometry, hidden = new Set()) {
  const shown = (kind, all) => (all ?? []).filter((_, n) => !hidden.has(partKey(kind, n)));
  const [outline, inner] = [[], []];
  for (const surface of shown("surface", geometry?.surfaces)) {
    const chords = chordLines(surface);
    inner.push(...chords);
    outline.push(...chords.slice(0, 1), ...chords.slice(-1));
    outline.push(
      ...surface.strips.flatMap((q) => [
        [q[0], q[1]],
        [q[3], q[2]],
      ]),
    );
  }
  for (const { nodes } of shown("body", geometry?.bodies)) {
    nodes.forEach((node, n) => {
      if (n > 0) {
        inner.push([nodes[n - 1].slice(0, 3), node.slice(0, 3)]);
      }
      outline.push(...hoop(node, nodes[Math.max(n - 1, 0)], nodes[Math.min(n + 1, nodes.length - 1)]));
    });
  }
  return { outline, inner };
}

/** A body's section at `node` across its axis from `before` to `after`, in PLOTMODE's 18 lines. */
function hoop(node, before, after) {
  const along = [0, 1, 2].map((k) => after[k] - before[k]);
  const size = Math.hypot(...along);
  const [x, y, z] = size === 0 ? along : along.map((d) => d / size);
  const [across, up] = [
    [-y, x, 0],
    [-z * x, -z * y, x * x + y * y],
  ];
  const at = (k) => {
    const angle = (2 * Math.PI * k) / 18;
    return [0, 1, 2].map((i) => node[i] + node[3] * (across[i] * Math.cos(angle) + up[i] * Math.sin(angle)));
  };
  return node[3] > 0 ? Array.from({ length: 18 }, (_, k) => [at(k), at(k + 1)]) : [];
}

/** The points that bound a drawing of the airplane (limits.f's GRLIMS): the surfaces' end chords and the bodies' ends. */
export function endPoints(geometry, hidden = new Set()) {
  const shown = (kind, all) => (all ?? []).filter((_, n) => !hidden.has(partKey(kind, n)));
  return [
    ...shown("surface", geometry?.surfaces).flatMap(({ strips }) =>
      strips.length === 0
        ? []
        : [strips[0][0], strips[0][3], strips[strips.length - 1][1], strips[strips.length - 1][2]],
    ),
    ...shown("body", geometry?.bodies).flatMap(({ nodes }) =>
      nodes.length === 0 ? [] : [nodes[0].slice(0, 3), nodes[nodes.length - 1].slice(0, 3)],
    ),
  ];
}
