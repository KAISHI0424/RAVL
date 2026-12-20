// T138: the 3D panel coloured by a run (media/geometry-scene.js): vanilla's
// per-panel colours by strip cl (geometry snapshot
// crates/ravl-lsp/tests/geometry/vanilla.avl.json, run fixture
// crates/ravl-lsp/tests/run/vanilla-strips.json), and the orientation
// triad against the camera's own basis.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { pathToFileURL } from "url";

type Vec = number[];
interface Scene {
  panelValues(g: unknown, r: unknown, q: string): { min: number; max: number; values: number[][] } | null;
  panelColours(panels: unknown[], values: number[], map: string, min: number, max: number): number[];
  triadAxes(az: number, el: number): { x: Vec; y: Vec; z: Vec };
  orbitPosition(t: Vec, d: number, az: number, el: number): Vec;
  VIEWS: Record<string, { azimuth: number; elevation: number }>;
}
interface Surface {
  name: string;
  image: boolean;
  spanwise: number;
  chordwise: number;
  panels: unknown[];
}

const ROOT = path.resolve(__dirname, "..", "..");
const CRATE = path.resolve(ROOT, "..", "..", "crates", "ravl-lsp", "tests");
const json = (p: string) => JSON.parse(fs.readFileSync(p, "utf8"));

async function scene(): Promise<Scene> {
  return (await import(pathToFileURL(path.join(ROOT, "media", "geometry-scene.js")).href)) as Scene;
}

test("vanilla coloured by strip cl, exact", async () => {
  const s = await scene();
  const g = json(path.join(CRATE, "geometry", "vanilla.avl.json"));
  const r = json(path.join(CRATE, "run", "vanilla-strips.json"));
  const v = s.panelValues(g, r, "cl");
  assert.ok(v);
  assert.strictEqual(v.min, -0.09183646212004226);
  assert.strictEqual(v.max, 1.3234354070366574);
  const hex = (c: number[], o: number) =>
    "#" +
    [0, 1, 2]
      .map((j) =>
        Math.round(c[o + j] * 255)
          .toString(16)
          .padStart(2, "0"),
      )
      .join("");
  const lines = (g.surfaces as Surface[]).map((f, i) => {
    const c = s.panelColours(f.panels, v.values[i], "rainbow", v.min, v.max);
    assert.strictEqual(c.length, f.panels.length * 18, f.name);
    // Every panel of a strip has its strip's colour.
    for (let k = 0; k < f.panels.length; k++) {
      assert.strictEqual(hex(c, k * 18), hex(c, Math.floor(k / f.chordwise) * f.chordwise * 18));
    }
    const strips = Array.from({ length: f.spanwise }, (_, k) => hex(c, k * f.chordwise * 18));
    return `${f.name}${f.image ? " (image)" : ""}: ${strips.join(" ")}`;
  });
  assert.deepStrictEqual(lines, [
    "Wing: #ff0000 #ff2500 #ff2200 #ff1b00 #ff1400 #ff1200 #ff1a00 #ff3100 #ff6600 #ffd500 #58ff00 #00fff5",
    "Wing (YDUP) (image): #ff0000 #ff2500 #ff2200 #ff1b00 #ff1400 #ff1200 #ff1a00 #ff3100 #ff6600 #ffd500 #58ff00 #00fff5",
    "H-stab: #0000ff #00e6ff #00ff04 #5fff00 #11ff00 #00fff8",
    "H-stab (YDUP) (image): #0000ff #00e6ff #00ff04 #5fff00 #11ff00 #00fff8",
    "V-stab: #0042ff #0042ff #0042ff #0042ff #0042ff",
  ]);
});

test("a run that doesn't match the geometry colours nothing", async () => {
  const s = await scene();
  const g = json(path.join(CRATE, "geometry", "vanilla.avl.json"));
  const r = json(path.join(CRATE, "run", "vanilla-strips.json"));
  const fewer = { cases: [{ surfaces: r.cases[0].surfaces.slice(1) }] };
  assert.strictEqual(s.panelValues(g, fewer, "cl"), null);
  const short = structuredClone(r);
  short.cases[0].surfaces[0].strips.pop();
  assert.strictEqual(s.panelValues(g, short, "cl"), null);
  assert.strictEqual(s.panelValues(g, null, "cl"), null);
  assert.strictEqual(s.panelValues(g, r, "no_such_key"), null);
});

/** The camera basis from its position and target, as three.js's lookAt builds it with z up. */
function cameraBasis(s: Scene, az: number, el: number) {
  const p = s.orbitPosition([0, 0, 0], 1, az, el);
  const f = p.map((x) => -x);
  const cross = (a: Vec, b: Vec) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const unit = (a: Vec) => a.map((x) => x / Math.hypot(...a));
  const right = unit(cross(f, [0, 0, 1]));
  const up = cross(right, unit(f));
  return { right, up };
}

test("the triad's axes follow the camera rotation", async () => {
  const s = await scene();
  for (let az = -3; az <= 3; az += 0.7) {
    for (let el = -1.4; el <= 1.4; el += 0.35) {
      const t = s.triadAxes(az, el);
      const { right, up } = cameraBasis(s, az, el);
      (["x", "y", "z"] as const).forEach((k, i) => {
        assert.ok(Math.abs(t[k][0] - right[i]) < 1e-12, `${k} right at ${az}, ${el}`);
        assert.ok(Math.abs(t[k][1] - up[i]) < 1e-12, `${k} up at ${az}, ${el}`);
      });
    }
  }
  const round = (v: Vec) => v.map((x) => Math.round(x * 1e4) / 1e4 + 0);
  const at = (name: string) => {
    const v = s.VIEWS[name];
    const t = s.triadAxes(v.azimuth, v.elevation);
    return { x: round(t.x), y: round(t.y), z: round(t.z) };
  };
  // Front: looking aft at the nose, y (right wing) to the screen's left, z up.
  assert.deepStrictEqual(at("front"), { x: [0, 0], y: [-1, 0], z: [0, 1] });
  // Top: nose up the screen, y to the right.
  assert.deepStrictEqual(at("top"), { x: [0, -1], y: [1, 0], z: [0, 0] });
  // Side: from the left, nose to the left, z up.
  assert.deepStrictEqual(at("side"), { x: [1, 0], y: [0, 0], z: [0, 1] });
});
