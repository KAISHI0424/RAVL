// T506: the model tree's nodes for the server's answers on AVL samples
// (the `ravl/model` snapshots of crates/ravl-lsp/tests/model/).

import * as assert from "assert";
import * as fs from "fs";
import * as path from "path";
import { test } from "node:test";
import type { Model } from "../tree/model";
import { badgeCount, buildNodes, type Node } from "../tree/nodes";

const SNAPS = path.resolve(__dirname, "..", "..", "..", "..", "crates", "ravl-lsp", "tests", "model");

function load(name: string): Model {
  return JSON.parse(fs.readFileSync(path.join(SNAPS, `${name}.json`), "utf8")) as Model;
}

/** One line per node: indent, label, description, icon, line. */
function dump(nodes: readonly Node[], depth = 0): string {
  return nodes
    .map(
      (n) =>
        `${"  ".repeat(depth)}${n.label}` +
        (n.description === undefined ? "" : ` [${n.description}]`) +
        ` <${n.icon}${n.error === true ? "!" : ""}>` +
        (n.line === undefined ? "" : ` @${n.line}`) +
        "\n" +
        dump(n.children, depth + 1),
    )
    .join("");
}

test("vanilla tree, exact", () => {
  const m = load("vanilla.avl");
  assert.strictEqual(
    dump(buildNodes(m)),
    `Plane Vanilla [Mach 0, Sref 9] <settings-gear> @0
Surfaces (3) <symbol-class>
  Wing [Nchord 8, Nspan 12] <symbol-class> @12
    Section 1 [y 0., chord 1.0] <symbol-property> @23
      flap [control] <symbol-event> @31
      aileron [control] <symbol-event> @34
    Section 2 [y 5.0, chord 0.6] <symbol-property> @40
      flap [control] <symbol-event> @48
      aileron [control] <symbol-event> @51
  H-stab [Nchord 6, Nspan 6] <symbol-class> @57
    Section 1 [y 0.0, chord 0.7] <symbol-property> @69
      elevator [control] <symbol-event> @74
    Section 2 [y 1.25, chord 0.42] <symbol-property> @77
      elevator [control] <symbol-event> @82
  V-stab [Nchord 6, Nspan 5] <symbol-class> @86
    Section 1 [y 0., chord 0.7] <symbol-property> @93
      rudder [control] <symbol-event> @98
    Section 2 [y 0., chord 0.42] <symbol-property> @101
      rudder [control] <symbol-event> @106
Bodies (0) <symbol-struct>
Controls (4) <symbol-event>
  flap [2 sections] <symbol-event> @31
    Wing, section 1 <symbol-property> @31
    Wing, section 2 <symbol-property> @48
  aileron [2 sections] <symbol-event> @34
    Wing, section 1 <symbol-property> @34
    Wing, section 2 <symbol-property> @51
  elevator [2 sections] <symbol-event> @74
    H-stab, section 1 <symbol-property> @74
    H-stab, section 2 <symbol-property> @82
  rudder [2 sections] <symbol-event> @98
    V-stab, section 1 <symbol-property> @98
    V-stab, section 2 <symbol-property> @106
Design variables (0) <symbol-constant>
`,
  );
  assert.strictEqual(badgeCount(m), 0);
});

test("bodies and design variables appear", () => {
  const bd = dump(buildNodes(load("bd.avl")));
  assert.match(bd, /^Bodies \(1\) <symbol-struct>\n {2}Fuse pod \[Nbody 12\] <symbol-struct> @10$/m);
  const des = buildNodes(load("testdes.avl"));
  const designs = des.find((n) => n.id === "designs");
  assert.ok(designs);
  assert.deepStrictEqual(
    designs.children.map((d) => d.label),
    ["Des1", "Des2", "Des3", "Des4", "Des5"],
  );
});

test("node ids are unique", () => {
  for (const name of ["vanilla.avl", "bd.avl", "testdes.avl"]) {
    const ids: string[] = [];
    const walk = (ns: readonly Node[]) => ns.forEach((n) => (ids.push(n.id), walk(n.children)));
    walk(buildNodes(load(name)));
    assert.strictEqual(new Set(ids).size, ids.length, name);
  }
});

test("an error shows on the configuration node and the badge", () => {
  const m: Model = {
    ...load("vanilla.avl"),
    status: "error",
    error: { line: 7, column: 3, message: "expected a number, found 'x'" },
    warnings: 0,
    header: null,
    summary: null,
  };
  const [config] = buildNodes(m);
  assert.strictEqual(config.label, "Plane Vanilla");
  assert.strictEqual(config.description, "error, line 8");
  assert.strictEqual(config.tooltip, "expected a number, found 'x'");
  assert.strictEqual(config.icon, "error");
  assert.strictEqual(config.error, true);
  assert.strictEqual(config.line, 7);
  assert.strictEqual(badgeCount(m), 1);
});

test("warnings show on the configuration node and the badge", () => {
  const m: Model = { ...load("vanilla.avl"), warnings: 2 };
  const [config] = buildNodes(m);
  assert.strictEqual(config.description, "Mach 0, Sref 9, 2 warnings");
  assert.strictEqual(config.icon, "warning");
  assert.strictEqual(badgeCount(m), 2);
  assert.strictEqual(buildNodes({ ...m, warnings: 1 })[0].description, "Mach 0, Sref 9, 1 warning");
});
