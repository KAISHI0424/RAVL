// Re-run on save (T121): which saved files change a run case's answer,
// and a debounce so a burst of saves re-runs once. Free of the vscode
// module so unit tests can load it.

/** Delay after the last save before the case re-runs. */
export const AUTORUN_DELAY_MS = 300;

/**
 * AVL's companion file of the `.avl` file `avl` (a path): the file name up
 * to and including its first `.`, then `ext` (`.ext` added to a name
 * without a `.`), as `ravl_io::case::companion_path` names it.
 */
export function companionPath(avl: string, ext: string): string {
  const cut = Math.max(avl.lastIndexOf("/"), avl.lastIndexOf("\\")) + 1;
  const dir = avl.slice(0, cut);
  const name = avl.slice(cut);
  const dot = name.indexOf(".");
  return dot < 0 ? `${dir}${name.trimEnd()}.${ext}` : `${dir}${name.slice(0, dot + 1)}${ext}`;
}

/** Paths compared as the file system does: case-insensitively on Windows. */
export function samePath(a: string, b: string, windows: boolean): boolean {
  const norm = (p: string) => (windows ? p.replace(/\\/g, "/").toLowerCase() : p);
  return norm(a) === norm(b);
}

/**
 * Whether saving `saved` changes the answer of a case of `avl`: the `.avl`
 * file itself, its `.run` and `.mass` files, or a file it reads (`links`:
 * the server's document links, its AFILE and BFILE files).
 */
export function affects(saved: string, avl: string, links: readonly string[], windows: boolean): boolean {
  return [avl, companionPath(avl, "run"), companionPath(avl, "mass"), ...links].some((p) =>
    samePath(saved, p, windows),
  );
}

/** Timers as `setTimeout` gives them (replaceable in tests). */
export interface Timers {
  set(fn: () => void, ms: number): unknown;
  clear(handle: unknown): void;
}

const REAL_TIMERS: Timers = {
  set: (fn, ms) => setTimeout(fn, ms),
  clear: (h) => clearTimeout(h as ReturnType<typeof setTimeout>),
};

/** Calls `fn` once `delay` ms after the last `trigger()`. */
export class Debouncer {
  private handle: unknown;

  constructor(
    private readonly fn: () => void,
    private readonly delay = AUTORUN_DELAY_MS,
    private readonly timers: Timers = REAL_TIMERS,
  ) {}

  trigger(): void {
    this.cancel();
    this.handle = this.timers.set(() => {
      this.handle = undefined;
      this.fn();
    }, this.delay);
  }

  /** Whether a call is waiting. */
  get pending(): boolean {
    return this.handle !== undefined;
  }

  cancel(): void {
    if (this.handle !== undefined) {
      this.timers.clear(this.handle);
      this.handle = undefined;
    }
  }
}
