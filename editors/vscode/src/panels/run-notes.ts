// T2837: which run the 3D view's colours are from, for the lines under its
// colour scale. Pure functions, tested in src/unit-test/run-notes.test.ts.

import type { RunEvent } from "../commands/report";
import type { RunCases } from "../tree/model";
import { caseApart, UNNAMED } from "../tree/nodes";
import { trimmedAs } from "./results-tables";

/** The title of run `e`'s case as its answer gives it, "" for none. */
function titleOf(e: RunEvent): string {
  const cases = (e.answer?.result as { cases?: { title?: unknown }[] } | null | undefined)?.cases;
  const title = cases?.[0]?.title;
  return typeof title !== "string" || title.trim() === UNNAMED ? "" : title.trim();
}

/**
 * The lines that say which run `e` is: "Run case 2: 10 deg. bank", or for a
 * case without a title what tells it from the file's others (`cases`, T2835:
 * "Run case 2: beta 5"); then a trim's targets, and `changed`: that the file
 * is no longer the one that ran.
 */
export function runNotes(e: RunEvent, cases: RunCases | undefined, changed: boolean): string[] {
  const c = cases?.cases.find((x) => x.number === e.case);
  const name = [titleOf(e), c === undefined ? "" : caseApart(c)].filter((t) => t !== "").join(", ");
  const trimmed = trimmedAs(e);
  return [
    `Run case ${e.case}${name === "" ? "" : `: ${name}`}`,
    ...(trimmed === undefined ? [] : [trimmed]),
    ...(changed ? ["The file has changed since this run"] : []),
  ];
}

/** Whether two states of a file read alike (line ends and a byte order mark apart). */
export function sameText(a: string, b: string): boolean {
  const plain = (t: string) => t.replace(/^\ufeff/, "").replace(/\r\n?/g, "\n");
  return plain(a) === plain(b);
}
