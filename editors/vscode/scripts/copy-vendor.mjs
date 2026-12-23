// Copies the parts of three.js the 3D geometry panel loads (T513) into
// out/vendor/three, so the packaged extension ships two files instead of the
// whole three package (node_modules/three is left out of the .vsix).
import { copyFileSync, mkdirSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const from = join(root, "node_modules", "three");
const to = join(root, "out", "vendor", "three");
mkdirSync(to, { recursive: true });
for (const [src, dst] of [
  ["build/three.module.js", "three.module.js"],
  ["build/three.core.js", "three.core.js"],
  ["LICENSE", "LICENSE"],
]) {
  copyFileSync(join(from, src), join(to, dst));
}

// T1409: the JSON schemas of the volar program's --json outputs
// (docs/schema), for package.json's jsonValidation (files named
// *.volar-COMMAND.json).
const schemas = join(root, "..", "..", "docs", "schema");
const schemasTo = join(root, "out", "schemas");
mkdirSync(schemasTo, { recursive: true });
for (const f of readdirSync(schemas).filter((n) => n.endsWith(".schema.json"))) {
  copyFileSync(join(schemas, f), join(schemasTo, f));
}
