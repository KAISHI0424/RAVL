// T2757: the modes table of any modes JSON: `resultTables` never throws and
// the lines under the table never show a missing number as `NaN`,
// `undefined` or `null`. Seeded, so that a failure comes back.

import * as assert from "assert";
import { test } from "node:test";
import type { RunAnswer } from "../commands/report";
import { MODES_TABLE, resultTables } from "../panels/results-tables";

type Json = Record<string, unknown>;

/** The word that `text` shows for a missing number, or null. */
function missingWord(text: string): string | null {
  return /NaN|undefined|null|\[object/.exec(text)?.[0] ?? null;
}

// The short period more often, for two of them in one table.
const SHORT = "short_period";
const NAMES = [SHORT, SHORT, SHORT, "phugoid", "dutch_roll", "roll", "spiral", "longitudinal", "mode_7"];
const LEVELS = ["one", "two", "three", "worse"];
const ROUNDS = 500;

/** Random modes JSON from one seed. */
class Any {
  constructor(private seed: number) {}

  next(): number {
    this.seed = (this.seed * 48271) % 2147483647;
    return this.seed / 2147483647;
  }

  chance(p: number): boolean {
    return this.next() < p;
  }

  of<T>(list: readonly T[]): T {
    return list[Math.floor(list.length * this.next())];
  }

  number(): number {
    return this.chance(0.1) ? 0 : (this.chance(0.5) ? 1 : -1) * 10 ** (12 * this.next() - 6);
  }

  /** A number, or what the JSON has without one. */
  value(): unknown {
    return this.chance(0.7) ? this.number() : this.of([null, "NaN", "Infinity", "-Infinity", undefined]);
  }

  /** `keys` of an object, each left out now and then. */
  some(keys: Readonly<Record<string, () => unknown>>): Json {
    const kept = Object.entries(keys).filter(() => this.chance(0.8));
    return Object.fromEntries(kept.map(([k, f]) => [k, f()]));
  }

  mode(): Json {
    const real = this.chance(0.5);
    const v = () => this.value();
    const level = () => this.of([...LEVELS, null]);
    return {
      name: this.of(NAMES),
      re: this.chance(0.9) ? this.number() : v(),
      im: real ? 0 : v(),
      ...this.some({
        natural_frequency: v,
        damping_ratio: v,
        period: v,
        time_to_half: v,
        time_to_double: v,
        time_constant: v,
        level,
        pair_level: level,
        n_alpha: v,
        cap: v,
        roll_sideslip: v,
        omega2_phi_beta: v,
        damping_frequency_rise: () => this.of([null, [], [v(), v(), v()]]),
        condition: v,
        requirement: () => this.of([null, "", "MIL-F-8785C 3.2.1.2"]),
        level_words: () => this.of([null, "", "acceptable"]),
        vector: () => this.of([null, [], [{ state: "u", re: v(), im: v() }]]),
      }),
    };
  }

  answer(): RunAnswer {
    const modes = Array.from({ length: Math.floor(9 * this.next()) }, () => this.mode());
    const margin = () => this.some({ offset: () => this.value(), offset_cref: () => this.number() });
    const cases = [
      {
        modes,
        ...this.some({
          cg_margin: () => this.of([null, { ...margin(), xcg: this.number(), frequency: this.of([0, 1]) }]),
          motion: () => this.of([null, {}]),
        }),
      },
    ];
    const levels = this.of([undefined, null, { category: "A", class: this.of(["I", "IIL", "IIC"]) }]);
    return { modes: { cases, levels } } as unknown as RunAnswer;
  }
}

function caption(a: RunAnswer): string {
  const table = resultTables(a, 1).tables.find((t) => t.title === MODES_TABLE);
  assert.ok(table);
  const notes = (table.notes ?? []).filter((n) => n !== null);
  return [table.caption ?? "", ...notes].join("\n");
}

test("T2757: any modes JSON has its table, and no line under it shows a missing number", () => {
  // How often each line stood under a table, so that the check sees them all.
  const seen = { pair: 0, overdamped: 0, grows: 0, zero: 0, dutch: 0, raised: 0, margin: 0, judged: 0, dash: 0 };
  for (let seed = 1; seed <= ROUNDS; seed++) {
    const a = new Any(seed * 2757).answer();
    const text = caption(a);
    assert.strictEqual(missingWord(text), null, `seed ${seed}: ${text}\n${JSON.stringify(a)}`);
    seen.pair += Number(text.includes("pair level"));
    seen.overdamped += Number(text.includes("one motion: frequency"));
    seen.grows += Number(text.includes("grows (past"));
    seen.zero += Number(/real roots(, one of which)? is zero/.test(text));
    seen.dutch += Number(text.includes("Dutch roll: |phi/beta|"));
    seen.raised += Number(text.includes("it raises"));
    seen.margin += Number(text.includes("CG margin"));
    seen.judged += Number(text.includes("time constant") || text.includes("time to double"));
    seen.dash += Number(text.includes("n/alpha - g/rad"));
  }
  for (const [line, times] of Object.entries(seen)) {
    assert.ok(times >= 3, `${line}: ${times} of ${ROUNDS}`);
  }
});

test("T2757: the check finds each word of a missing number", () => {
  const good = "short period: n/alpha - g/rad, pair level 3";
  assert.strictEqual(missingWord(good), null);
  for (const word of ["NaN", "undefined", "null", "[object"]) {
    assert.strictEqual(missingWord(good.replace("-", word)), word);
  }
});

// T3098: the JSON of a mode at exactly zero (crates/volar-cli/tests/zero_root_json.rs).
test("a mode at zero has a dash for its damping ratio", () => {
  const spiral = {
    name: "spiral",
    re: 0,
    im: 0,
    natural_frequency: 0,
    damping_ratio: "NaN",
    period: null,
    time_to_half: null,
    time_to_double: null,
    vector: [],
  };
  const a = { modes: { cases: [{ case: 1, modes: [spiral] }] } } as unknown as RunAnswer;
  const table = resultTables(a, 1).tables.find((t) => t.title === MODES_TABLE);
  assert.deepStrictEqual(table?.rows, [["spiral", "0.00000", "0.00000", "0.00000", "-", "-", "-", "-"]]);
});
