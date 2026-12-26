// T1838: the CI stand-in for the `volar` program (test/stand-in/volar.js,
// used by the "stand-in" extension test config) answers from the volar-lsp
// fixtures exactly, and refuses everything else as volar does a failed case.

import * as assert from "assert";
import { spawnSync } from "child_process";
import * as fs from "fs";
import * as os from "os";
import * as path from "path";
import { test } from "node:test";

const ROOT = path.resolve(__dirname, "..", "..");
const STAND_IN = path.join(ROOT, "test", "stand-in", "volar.js");
const FIXTURES = path.resolve(ROOT, "..", "..", "crates", "volar-lsp", "tests", "run");
const RUNS = path.resolve(ROOT, "..", "..", "reference", "avl-3.52", "runs");

function volar(...args: string[]) {
  const r = spawnSync(process.execPath, [STAND_IN, ...args], { encoding: "utf8" });
  return { status: r.status, stdout: r.stdout, stderr: r.stderr };
}

function read(name: string) {
  return JSON.parse(fs.readFileSync(path.join(FIXTURES, name), "utf8"));
}

test("T1838: the stand-in answers from the fixtures", () => {
  const bd = path.join(RUNS, "bd.avl");
  const vanilla = path.join(RUNS, "vanilla.avl");
  const answers: [string[], unknown][] = [
    [["solve", bd, "--case", "1", "--json", "--quiet", "--elements"], read("bd.json").result],
    [["trim", bd, "--case", "1", "--json", "--quiet", "--cl", "0.5"], read("bd.json").result],
    [["derivs", bd, "--case", "1", "--json", "--quiet"], read("bd.json").derivatives],
    [["modes", bd, "--case", "1", "--json", "--quiet"], read("bd-modes.json").modes],
    [["solve", bd, "--case", "2", "--json", "--quiet"], read("bd-2.json").result],
    [["derivs", bd, "--case", "2", "--json", "--quiet"], read("bd-2.json").derivatives],
    [["solve", vanilla, "--case", "1", "--json", "--quiet"], read("vanilla-strips.json")],
  ];
  for (const [args, want] of answers) {
    const r = volar(...args);
    assert.strictEqual(r.status, 0, `${args.join(" ")}: ${r.stderr}`);
    assert.deepStrictEqual(JSON.parse(r.stdout), want, args.join(" "));
  }
});

test("T1839: the stand-in prints its sweep summary, valid against the schema's keys", () => {
  const r = volar("sweep", "--summary", path.join("x", "stand-in.csv"), "--json");
  assert.strictEqual(r.status, 0, r.stderr);
  const summary = JSON.parse(r.stdout);
  const schema = JSON.parse(
    fs.readFileSync(path.resolve(ROOT, "..", "..", "docs", "schema", "sweep-summary.schema.json"), "utf8"),
  ) as { required: string[] };
  assert.deepStrictEqual(Object.keys(summary).sort(), [...schema.required].sort());
  assert.deepStrictEqual(summary.failed_rows, [3, 6]);
  const other = volar("sweep", "--summary", "out.csv", "--json");
  assert.strictEqual(other.status, 1);
  assert.match(other.stderr, /^stand-in volar: no summary/);
});

test("T1840: the stand-in reruns the failed rows of its CSV", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "volar-standin-unit-"));
  const csv = path.join(dir, "stand-in.csv");
  fs.writeFileSync(csv, "alpha,CL,CD,error\n");
  const r = volar("sweep", path.join(dir, "t.sweep.toml"), "--rerun-failed", csv, "--output", csv, "--force", "--json");
  assert.strictEqual(r.status, 0, r.stderr);
  const answer = JSON.parse(r.stdout);
  // T3056: the keys of the program's own answer.
  const schema = JSON.parse(
    fs.readFileSync(path.resolve(ROOT, "..", "..", "docs", "schema", "sweep-rerun.schema.json"), "utf8"),
  ) as { required: string[] };
  assert.deepStrictEqual(Object.keys(answer).sort(), [...schema.required].sort());
  assert.deepStrictEqual(answer.rerun, { before: 2, after: 0 });
  assert.deepStrictEqual([answer.summary.solved, answer.summary.failed, answer.summary.failed_rows], [6, 0, []]);
  const again = JSON.parse(volar("sweep", "--summary", csv, "--json").stdout);
  assert.strictEqual(again.failed, 0);
  fs.rmSync(dir, { recursive: true, force: true });
});

test("T1838: the stand-in refuses what it cannot answer", () => {
  const bd = path.join(RUNS, "bd.avl");
  for (const args of [
    ["solve", bd, "--case", "3", "--json", "--quiet"],
    ["modes", bd, "--case", "2", "--json", "--quiet"],
    ["derivs", path.join(RUNS, "vanilla.avl"), "--case", "1", "--json", "--quiet"],
    ["solve", path.join(RUNS, "b737.avl"), "--case", "1", "--json", "--quiet"],
    ["solve", bd, "--case", "1"],
  ]) {
    const r = volar(...args);
    assert.strictEqual(r.status, 1, args.join(" "));
    assert.strictEqual(r.stdout, "", args.join(" "));
    assert.match(r.stderr, /^stand-in volar: no /, args.join(" "));
  }
});
