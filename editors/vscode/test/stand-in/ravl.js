#!/usr/bin/env node
// T1833: a stand-in for the `ravl` program in the extension's CI tests
// (which have no real one): `ravl solve|derivs FILE --case N --json ...`
// prints the ravl-lsp test fixtures of bd.avl (crates/ravl-lsp/tests/run:
// bd.json for case 1, bd-2.json for case 2) and fails for other cases,
// as `ravl` does for a case it can't solve.
"use strict";
const fs = require("fs");
const path = require("path");

const [command, file, ...rest] = process.argv.slice(2);
const n = Number(rest[rest.indexOf("--case") + 1]);
const fixture = { 1: "bd.json", 2: "bd-2.json" }[n];
if (path.basename(file ?? "") !== "bd.avl" || fixture === undefined || !rest.includes("--json")) {
  process.stderr.write(`stand-in ravl: no answer for ${command} ${file} case ${n}\n`);
  process.exit(1);
}
const dir = path.resolve(__dirname, "..", "..", "..", "..", "crates", "ravl-lsp", "tests", "run");
const answer = JSON.parse(fs.readFileSync(path.join(dir, fixture), "utf8"));
const out = { solve: answer.result, derivs: answer.derivatives }[command];
if (out === undefined || out === null) {
  process.stderr.write(`stand-in ravl: no ${command} answer\n`);
  process.exit(1);
}
process.stdout.write(`${JSON.stringify(out)}\n`);
