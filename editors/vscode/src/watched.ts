// T2384: the files whose changes on disk the language server hears of
// (`synchronize.fileEvents`): sweep files read the model, mass and run
// files they name, so their diagnostics and hints follow those files.

/** The glob of the watched files. */
export const WATCHED_FILES = "**/*.{avl,mass,run}";

/** T2385: the files a folder watcher outside the workspace looks at. */
export const FOLDER_FILES = "*.{avl,mass,run}";

/**
 * T2385: how many open sweep documents each folder outside the workspace
 * has, so one watcher per folder lives while any of them is open.
 */
export class FolderWatches {
  private readonly counts = new Map<string, number>();

  /** A sweep document opened in `folder`: true when it is the first one. */
  open(folder: string): boolean {
    const n = this.counts.get(folder) ?? 0;
    this.counts.set(folder, n + 1);
    return n === 0;
  }

  /** One closed: true when it was the last, so its watcher goes. */
  close(folder: string): boolean {
    const n = this.counts.get(folder);
    if (n === undefined) {
      return false;
    }
    if (n <= 1) {
      this.counts.delete(folder);
      return true;
    }
    this.counts.set(folder, n - 1);
    return false;
  }

  /** The folders being watched, sorted. */
  folders(): string[] {
    return [...this.counts.keys()].sort();
  }
}
