// T121: which saves re-run the results panel's case, and the debounce.

import * as assert from "assert";
import { test } from "node:test";
import { AUTORUN_DELAY_MS, Debouncer, affects, companionPath, samePath, type Timers } from "../commands/autorun";

test("companion files as AVL names them", () => {
  assert.strictEqual(companionPath("/r/b737.avl", "run"), "/r/b737.run");
  assert.strictEqual(companionPath("/r/b737.avl", "mass"), "/r/b737.mass");
  assert.strictEqual(companionPath("/r/a.b.avl", "run"), "/r/a.run");
  assert.strictEqual(companionPath("/r.d/plane", "mass"), "/r.d/plane.mass");
  assert.strictEqual(companionPath("C:\\dev\\RAVL\\bd.avl", "run"), "C:\\dev\\RAVL\\bd.run");
});

test("saves that change the case", () => {
  const avl = "/r/vanilla.avl";
  const links = ["/r/sd7037.dat", "/r/fuse.bod"];
  for (const p of ["/r/vanilla.avl", "/r/vanilla.run", "/r/vanilla.mass", "/r/sd7037.dat", "/r/fuse.bod"]) {
    assert.ok(affects(p, avl, links, false), p);
  }
  for (const p of ["/r/b737.avl", "/r/vanilla.sweep.toml", "/x/vanilla.run", "/r/Vanilla.run"]) {
    assert.ok(!affects(p, avl, links, false), p);
  }
  // Windows: drive letters and slashes as VS Code gives them.
  assert.ok(affects("c:\\dev\\RAVL\\Vanilla.RUN", "C:\\dev\\RAVL\\vanilla.avl", [], true));
  assert.ok(samePath("d:/x/a.dat", "D:\\x\\A.dat", true));
  assert.ok(!samePath("d:/x/a.dat", "D:\\x\\A.dat", false));
});

/** Timers driven by hand: `advance(ms)` runs what is due. */
function fakeTimers() {
  let now = 0;
  let next = 0;
  const due = new Map<number, { at: number; fn: () => void }>();
  const timers: Timers = {
    set: (fn, ms) => {
      due.set(++next, { at: now + ms, fn });
      return next;
    },
    clear: (h) => void due.delete(h as number),
  };
  const advance = (ms: number) => {
    now += ms;
    for (const [h, t] of [...due]) {
      if (t.at <= now) {
        due.delete(h);
        t.fn();
      }
    }
  };
  return { timers, advance };
}

test("the debounce runs once, 300 ms after the last save", () => {
  assert.strictEqual(AUTORUN_DELAY_MS, 300);
  const { timers, advance } = fakeTimers();
  let runs = 0;
  const d = new Debouncer(() => runs++, AUTORUN_DELAY_MS, timers);
  d.trigger();
  advance(200);
  d.trigger();
  advance(299);
  assert.strictEqual(runs, 0);
  assert.ok(d.pending);
  advance(1);
  assert.strictEqual(runs, 1);
  assert.ok(!d.pending);
  advance(1000);
  assert.strictEqual(runs, 1);
  d.trigger();
  d.cancel();
  advance(1000);
  assert.strictEqual(runs, 1);
});
