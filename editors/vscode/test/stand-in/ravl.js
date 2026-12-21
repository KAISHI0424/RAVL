#!/usr/bin/env node
// T1833: a stand-in for the `ravl` program in the extension's CI tests
// (which have no real one): `ravl solve|trim|derivs|modes FILE --case N --json ...`
// prints the ravl-lsp test fixtures of bd.avl (crates/ravl-lsp/tests/run:
// bd.json for case 1, bd-2.json for case 2; T1834: bd-modes.json for the
// modes of case 1) and fails for other cases,
// as `ravl` does for a case it can't solve.
"use strict";
const fs = require("fs");
const path = require("path");

const [command, file, ...rest] = process.argv.slice(2);
// T1839: `ravl sweep --summary stand-in.csv --json` prints test/stand-in/summary.json.
if (command === "sweep" && file === "--summary" && rest.includes("--json")) {
  if (path.basename(rest[0] ?? "") !== "stand-in.csv") {
    process.stderr.write(`stand-in ravl: no summary for ${rest[0]}\n`);
    process.exit(1);
  }
  process.stdout.write(fs.readFileSync(path.join(__dirname, "summary.json"), "utf8"));
  process.exit(0);
}
const n = Number(rest[rest.indexOf("--case") + 1]);
// T1837: vanilla.avl case 1 from vanilla-strips.json (a solve answer with its strips, no derivatives).
const fixtures = { "bd.avl": { 1: "bd.json", 2: "bd-2.json" }, "vanilla.avl": { 1: "vanilla-strips.json" } };
const fixture = (fixtures[path.basename(file ?? "")] ?? {})[n];
if (fixture === undefined || !rest.includes("--json")) {
  process.stderr.write(`stand-in ravl: no answer for ${command} ${file} case ${n}\n`);
  process.exit(1);
}
const dir = path.resolve(__dirname, "..", "..", "..", "..", "crates", "ravl-lsp", "tests", "run");
const read = JSON.parse(fs.readFileSync(path.join(dir, fixture), "utf8"));
const answer = "cases" in read ? { result: read, derivatives: null } : read;
// T1834: `ravl modes` for case 1 from bd-modes.json (the modes table without the eigenvectors).
const modes =
  n === 1 && fixture === "bd.json"
    ? JSON.parse(fs.readFileSync(path.join(dir, "bd-modes.json"), "utf8")).modes
    : undefined;
// T1835: `ravl trim` answers as the solve does (the heading names the targets).
const out = { solve: answer.result, trim: answer.result, derivs: answer.derivatives, modes }[command];
if (out === undefined || out === null) {
  process.stderr.write(`stand-in ravl: no ${command} answer\n`);
  process.exit(1);
}
process.stdout.write(`${JSON.stringify(out)}\n`);
