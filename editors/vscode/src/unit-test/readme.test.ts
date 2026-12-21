// T1825: the README's "Running cases" section explains every command that
// runs cases, by the title the command palette shows.

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";

const ROOT = path.resolve(__dirname, "..", "..");

test("T1825: README's Running cases section names every run command", () => {
  const readme = fs.readFileSync(path.join(ROOT, "README.md"), "utf8");
  const start = readme.indexOf("\n## Running cases\n");
  assert.ok(start >= 0, "no Running cases section");
  const next = readme.indexOf("\n## ", start + 1);
  const section = readme.slice(start, next < 0 ? undefined : next).replace(/\s+/g, " ");
  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, "package.json"), "utf8"));
  const titles = new Map<string, string>(
    (pkg.contributes.commands as { command: string; title: string }[]).map((c) => [c.command, c.title]),
  );
  const run = ["runCase", "runAllCases", "runFailedCases", "cancelRuns", "trim", "trimToCl", "showModes"];
  for (const id of run) {
    const title = titles.get(`ravl.${id}`);
    assert.ok(title !== undefined, `ravl.${id} has no title`);
    assert.ok(section.includes(`**${title}**`), `the section does not name **${title}**`);
  }
  // The queue, the stop and the status bar are explained.
  for (const words of ["run queue", "status bar", "Back to all cases", "still follow", "Run N failed"]) {
    assert.ok(section.includes(words), words);
  }
});
