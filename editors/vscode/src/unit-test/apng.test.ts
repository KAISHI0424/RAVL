// T2871: the animated PNG file, read back chunk by chunk.
import * as assert from "assert";
import { test } from "node:test";
import * as zlib from "zlib";
import { animatedPng, chunksOf, crc32 } from "../panels/apng";

const SIGNATURE = Buffer.from("89504e470d0a1a0a", "hex");

/** A PNG file of the chunks, with zlib's checksums where Node has them. */
function file(chunks: [string, Buffer][]): Buffer {
  const parts = chunks.map(([kind, body]) => {
    const all = Buffer.concat([Buffer.alloc(4), Buffer.from(kind, "latin1"), body, Buffer.alloc(4)]);
    all.writeUInt32BE(body.length, 0);
    all.writeUInt32BE(crc32(all.subarray(4, -4)), all.length - 4);
    return all;
  });
  return Buffer.concat([SIGNATURE, ...parts]);
}

/** A picture of `width` by 2 pixels, all of one grey, its data in `pieces` chunks. */
function picture(width: number, grey: number, pieces = 1): Buffer {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(2, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const row = Buffer.from([0, ...Array<number>(3 * width).fill(grey)]);
  const data = zlib.deflateSync(Buffer.concat([row, row]));
  const cut = Math.ceil(data.length / pieces);
  const idat = Array.from({ length: pieces }, (_, k): [string, Buffer] => [
    "IDAT",
    data.subarray(k * cut, (k + 1) * cut),
  ]);
  return file([["IHDR", header], ["sRGB", Buffer.from([0])], ...idat, ["IEND", Buffer.alloc(0)]]);
}

test("the checksum is PNG's", () => {
  // The IEND chunk every PNG file ends with, and the CRC's usual check value.
  assert.strictEqual(crc32(Buffer.from("IEND")), 0xae426082);
  assert.strictEqual(crc32(Buffer.from("123456789")), 0xcbf43926);
  assert.strictEqual(crc32(Buffer.alloc(0)), 0);
});

test("an animated PNG holds its pictures' data, in order, and loops", () => {
  const pictures = [picture(3, 10, 2), picture(3, 20), picture(3, 30, 3)];
  const made = animatedPng(pictures, 20);
  const chunks = chunksOf(made);
  assert.deepStrictEqual(
    chunks.map((c) => c.kind),
    ["IHDR", "acTL", "sRGB", "fcTL", "IDAT", "IDAT", "fcTL", "fdAT", "fcTL", "fdAT", "fdAT", "fdAT", "IEND"],
  );
  // Written again by the test's own hand, checksums and all.
  assert.ok(made.equals(file(chunks.map((c) => [c.kind, c.body]))));
  // Three frames, played for ever.
  assert.strictEqual(chunks[1].body.toString("hex"), "0000000300000000");
  // Each frame: its number, 3 by 2 at 0 0, 1/20 s, written over what was there.
  const fctl = (n: number) => `${n.toString(16).padStart(8, "0")}0000000300000002000000000000000000010014` + "0000";
  assert.deepStrictEqual(
    chunks.filter((c) => c.kind === "fcTL").map((c) => c.body.toString("hex")),
    [fctl(0), fctl(1), fctl(3)],
  );
  const sequence = chunks.filter((c) => /^f[cd]/.test(c.kind)).map((c) => c.body.readUInt32BE(0));
  assert.deepStrictEqual(sequence, [0, 1, 2, 3, 4, 5, 6]);
  // The data of each frame is the picture's own.
  const data: Buffer[][] = [];
  for (const { kind, body } of chunks) {
    if (kind === "fcTL") {
      data.push([]);
    } else if (kind === "IDAT" || kind === "fdAT") {
      data[data.length - 1].push(kind === "IDAT" ? body : body.subarray(4));
    }
  }
  const greys = data.map((d) => zlib.inflateSync(Buffer.concat(d)));
  assert.deepStrictEqual(
    greys.map((g) => [g.length, g[1], g[19]]),
    [
      [20, 10, 10],
      [20, 20, 20],
      [20, 30, 30],
    ],
  );
});

test("what isn't an animation is refused", () => {
  const one = picture(3, 10);
  assert.strictEqual(chunksOf(animatedPng([one], 20))[1].body.readUInt32BE(0), 1);
  assert.throws(() => animatedPng([], 20), /^Error: no pictures to play$/);
  assert.throws(() => animatedPng([one, picture(4, 10)], 20), /^Error: picture 2 is unlike the first$/);
  assert.throws(() => animatedPng([Buffer.from("GIF89a..")], 20), /^Error: not a PNG file$/);
  for (const cut of [1, 5, one.length - 10]) {
    assert.throws(() => animatedPng([one.subarray(0, -cut)], 20), /^Error: a PNG file cut short$/, `${cut}`);
  }
});
