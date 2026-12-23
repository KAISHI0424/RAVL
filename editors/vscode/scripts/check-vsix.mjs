// Checks that a .vsix holds the given programs in extension/server/ (T1618):
// node scripts/check-vsix.mjs volar-linux-x64.vsix volar-lsp volar
// Reads the zip's central directory itself: unzip is not on every runner.
import * as fs from "fs";

const [file, ...programs] = process.argv.slice(2);
const zip = fs.readFileSync(file);

/** The names in the central directory (a 46-byte header, then the name). */
function* entries() {
  const end = zip.lastIndexOf("PK\x05\x06", undefined, "latin1");
  if (end < 0) {
    throw new Error(`${file} is not a zip file`);
  }
  let at = zip.readUInt32LE(end + 16);
  for (let k = zip.readUInt16LE(end + 10); k > 0; k--) {
    const [name, extra, comment] = [28, 30, 32].map((o) => zip.readUInt16LE(at + o));
    yield { name: zip.toString("utf8", at + 46, at + 46 + name), size: zip.readUInt32LE(at + 24) };
    at += 46 + name + extra + comment;
  }
}

const sizes = new Map(Array.from(entries(), (e) => [e.name, e.size]));
const missing = programs.filter((p) => !(sizes.get(`extension/server/${p}`) > 0));
if (programs.length === 0 || missing.length > 0) {
  console.error(`${file}: no ${missing.join(", ") || "programs named"} in extension/server/`);
  process.exit(1);
}
for (const p of programs) {
  console.log(`${file}: extension/server/${p}, ${sizes.get(`extension/server/${p}`)} bytes`);
}
