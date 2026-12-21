// T1627: a jump from the 3D view opens the document in its own editor group.

import * as assert from "assert";
import { test } from "node:test";
import { jumpColumn } from "../panels/columns";

test("the group already showing the document", () => {
  const shown = [
    { uri: "file:///r/b737.run", column: 1 },
    { uri: "file:///r/b737.avl", column: 2 },
  ];
  assert.strictEqual(jumpColumn("file:///r/b737.avl", shown), 2);
  assert.strictEqual(jumpColumn("file:///r/b737.run", shown), 1);
});

test("else any visible text editor's group, else none", () => {
  assert.strictEqual(jumpColumn("file:///r/bd.avl", [{ uri: "file:///r/b737.avl", column: 3 }]), 3);
  assert.strictEqual(jumpColumn("file:///r/bd.avl", []), undefined);
  assert.strictEqual(jumpColumn("file:///r/bd.avl", [{ uri: "file:///r/bd.avl", column: undefined }]), undefined);
  assert.strictEqual(
    jumpColumn("file:///r/bd.avl", [
      { uri: "file:///r/bd.avl", column: undefined },
      { uri: "file:///r/x.avl", column: 2 },
    ]),
    2,
  );
});
