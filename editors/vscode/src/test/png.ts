// T2857: reads the PNG files the 3D view writes (8 bits a channel, with or
// without alpha, not interlaced), for the tests to look at their pixels.
import * as assert from "assert";
import * as zlib from "zlib";

export interface Picture {
  readonly width: number;
  readonly height: number;
  /** Red, green, blue and alpha of each pixel, row by row. */
  readonly pixels: Buffer;
}

export function png(file: Buffer): Picture {
  assert.strictEqual(file.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
  const data: Buffer[] = [];
  let [width, height, channels] = [0, 0, 0];
  for (let at = 8; at < file.length; ) {
    const length = file.readUInt32BE(at);
    const kind = file.toString("latin1", at + 4, at + 8);
    const body = file.subarray(at + 8, at + 8 + length);
    if (kind === "IHDR") {
      [width, height] = [body.readUInt32BE(0), body.readUInt32BE(4)];
      const [depth, colour, , , interlace] = body.subarray(8);
      assert.ok(depth === 8 && (colour === 2 || colour === 6) && interlace === 0, `${depth} ${colour} ${interlace}`);
      channels = colour === 6 ? 4 : 3;
    } else if (kind === "IDAT") {
      data.push(body);
    }
    at += 12 + length;
  }
  const raw = zlib.inflateSync(Buffer.concat(data));
  const row = width * channels;
  assert.strictEqual(raw.length, height * (row + 1));
  const pixels = Buffer.alloc(width * height * 4, 255);
  let above = Buffer.alloc(row);
  for (let y = 0; y < height; y++) {
    const filter = raw[y * (row + 1)];
    const line = Buffer.from(raw.subarray(y * (row + 1) + 1, (y + 1) * (row + 1)));
    for (let x = 0; x < row; x++) {
      const left = x < channels ? 0 : line[x - channels];
      const corner = x < channels ? 0 : above[x - channels];
      line[x] += [0, left, above[x], (left + above[x]) >> 1, paeth(left, above[x], corner)][filter];
    }
    for (let x = 0; x < width; x++) {
      line.copy(pixels, 4 * (y * width + x), x * channels, (x + 1) * channels);
    }
    above = line;
  }
  return { width, height, pixels };
}

/** The PNG format's Paeth predictor: of `a` (left), `b` (above) and `c` (above left) the nearest to a + b - c. */
function paeth(a: number, b: number, c: number): number {
  const [pa, pb, pc] = [Math.abs(b - c), Math.abs(a - c), Math.abs(a + b - 2 * c)];
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}
