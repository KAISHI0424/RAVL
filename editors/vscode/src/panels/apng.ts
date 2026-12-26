// T2871: PNG pictures of one size as one animated PNG (the PNG
// specification's acTL, fcTL and fdAT chunks), which browsers and picture
// viewers play. Its pixels are the pictures' own data, moved and not packed
// again; a program that knows only PNG shows the first.

const SIGNATURE = Buffer.from("89504e470d0a1a0a", "hex");

interface Chunk {
  readonly kind: string;
  readonly body: Buffer;
}

const CRC = Uint32Array.from({ length: 256 }, (_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) {
    c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  }
  return c;
});

/** The PNG format's checksum of `data`. */
export function crc32(data: Uint8Array): number {
  let c = 0xffffffff;
  for (const b of data) {
    c = CRC[(c ^ b) & 0xff] ^ (c >>> 8);
  }
  return (c ^ 0xffffffff) >>> 0;
}

/** The chunks of the PNG file `file`; throws for one that isn't. */
export function chunksOf(file: Buffer): Chunk[] {
  if (!file.subarray(0, 8).equals(SIGNATURE)) {
    throw new Error("not a PNG file");
  }
  const chunks: Chunk[] = [];
  for (let at = 8; at < file.length; ) {
    const end = at + 8 <= file.length ? at + 12 + file.readUInt32BE(at) : Infinity;
    if (end > file.length) {
      throw new Error("a PNG file cut short");
    }
    chunks.push({ kind: file.toString("latin1", at + 4, at + 8), body: file.subarray(at + 8, end - 4) });
    at = end;
  }
  return chunks;
}

function chunk(kind: string, ...parts: Buffer[]): Buffer<ArrayBuffer> {
  const body = Buffer.concat([Buffer.from(kind, "latin1"), ...parts]);
  const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
  length.writeUInt32BE(body.length - 4);
  sum.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, sum]);
}

/** The numbers as big-endian 32-bit ones. */
function words(...values: number[]): Buffer {
  const b = Buffer.alloc(4 * values.length);
  values.forEach((v, k) => b.writeUInt32BE(v, 4 * k));
  return b;
}

/** `files` (PNG files alike in size and colours) as one that plays them `rate` a second, over and over. */
export function animatedPng(files: readonly Buffer[], rate: number): Buffer<ArrayBuffer> {
  const frames = files.map(chunksOf);
  const header = frames[0]?.find((c) => c.kind === "IHDR")?.body;
  if (header === undefined) {
    throw new Error("no pictures to play");
  }
  const size = header.subarray(0, 8);
  // One number for every fcTL and fdAT.
  let sequence = 0;
  const out = [SIGNATURE, chunk("IHDR", header), chunk("acTL", words(files.length, 0))];
  frames.forEach((chunks, k) => {
    if (!chunks.some((c) => c.kind === "IHDR" && c.body.equals(header))) {
      throw new Error(`picture ${k + 1} is unlike the first`);
    }
    if (k === 0) {
      // What is between the header and the data: the colours' profile.
      const data = chunks.findIndex((c) => c.kind === "IDAT");
      out.push(...chunks.slice(1, data).map((c) => chunk(c.kind, c.body)));
    }
    // At 0 0; 1 / rate seconds; the whole picture is written over (0 0).
    const delay = Buffer.alloc(6);
    delay.writeUInt16BE(1, 0);
    delay.writeUInt16BE(rate, 2);
    out.push(chunk("fcTL", words(sequence++), size, words(0, 0), delay));
    for (const { body } of chunks.filter((c) => c.kind === "IDAT")) {
      out.push(k === 0 ? chunk("IDAT", body) : chunk("fdAT", words(sequence++), body));
    }
  });
  return Buffer.concat([...out, chunk("IEND")]);
}
