// T2384: the files whose changes on disk the language server hears of
// (`synchronize.fileEvents`): sweep files read the model, mass and run
// files they name, so their diagnostics and hints follow those files.

/** The glob of the watched files. */
export const WATCHED_FILES = "**/*.{avl,mass,run}";
