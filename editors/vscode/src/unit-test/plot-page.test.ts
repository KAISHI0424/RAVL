// The pictures of the plots and the 3D view (media/plot-page.js): one that
// can't be decoded, or never answers, is tried again.

import * as assert from "node:assert";
import * as path from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";

const PAGE = pathToFileURL(path.resolve(__dirname, "../../media/plot-page.js")).href;

test("a picture is tried three times, whether decoding fails or never answers", async () => {
  const { decoded } = await import(PAGE);
  const page = globalThis as { Image?: unknown };
  const before = page.Image;
  let made: { src: string }[] = [];
  /** Pictures whose decode does what `answers` say, one after another. */
  const images = (answers: ("ok" | "fails" | "hangs")[]) => {
    made = [];
    page.Image = class {
      src = "";
      private readonly answer = answers[made.push(this) - 1];
      decode(): Promise<void> {
        return this.answer === "ok"
          ? Promise.resolve()
          : this.answer === "fails"
            ? Promise.reject(new Error("The source image cannot be decoded."))
            : new Promise(() => undefined);
      }
    };
  };
  try {
    for (const answers of [["ok"], ["fails", "ok"], ["hangs", "fails", "ok"], ["hangs", "hangs", "ok"]] as const) {
      images([...answers]);
      const image = await decoded("data:a", 20);
      assert.strictEqual(made.length, answers.length);
      assert.strictEqual(image, made[made.length - 1]);
      assert.ok(made.every((m) => m.src === "data:a"));
    }
    images(["fails", "fails", "fails"]);
    await assert.rejects(decoded("data:a", 20), /cannot be decoded/);
    assert.strictEqual(made.length, 3);
    images(["fails", "fails", "hangs"]);
    await assert.rejects(decoded("data:a", 20), /not ready in time/);
  } finally {
    page.Image = before;
  }
});
