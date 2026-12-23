// T501: snapshot of the colours of every AVL sample `.avl`, `.mass` and `.run`
// file. Run `npm run test:grammar -- --update` (sets VOLAR_UPDATE_SNAPSHOTS)
// to rewrite them after an intended grammar change, then review the diff.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import { EXTENSION_DIR, SAMPLES_DIR, snapshot, tokenize } from "./tokenize";

const SNAP_DIR = path.join(EXTENSION_DIR, "test", "grammar", "snapshots");
const UPDATE = process.env.VOLAR_UPDATE_SNAPSHOTS === "1";

const SCOPES: Record<string, string> = {
  ".avl": "source.avl",
  ".mass": "source.avl-mass",
  ".run": "source.avl-run",
};

const samples = fs
  .readdirSync(SAMPLES_DIR)
  .filter((f) => path.extname(f) in SCOPES)
  .sort();

test("the sample folder has .avl, .mass and .run files", () => {
  for (const ext of Object.keys(SCOPES)) {
    assert.ok(samples.some((f) => f.endsWith(ext)), `no ${ext} sample`);
  }
});

test("every snapshot belongs to a sample", () => {
  if (!fs.existsSync(SNAP_DIR)) {
    return;
  }
  for (const snap of fs.readdirSync(SNAP_DIR)) {
    assert.ok(samples.includes(snap.replace(/\.snap$/, "")), `stale snapshot ${snap}`);
  }
});

for (const name of samples) {
  test(`colours of ${name}`, async () => {
    const source = fs.readFileSync(path.join(SAMPLES_DIR, name), "latin1");
    const got = snapshot(await tokenize(SCOPES[path.extname(name)], source), source);
    const file = path.join(SNAP_DIR, `${name}.snap`);
    if (UPDATE) {
      fs.mkdirSync(SNAP_DIR, { recursive: true });
      fs.writeFileSync(file, got);
      return;
    }
    assert.ok(fs.existsSync(file), `missing snapshot ${file}: run with VOLAR_UPDATE_SNAPSHOTS=1`);
    assert.strictEqual(got, fs.readFileSync(file, "utf8").replace(/\r\n/g, "\n"), name);
  });
}
