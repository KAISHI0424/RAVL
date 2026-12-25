// The styles of the notes put on a plot, for every page that has them.

/** T2887: the styles of media/plot-notes.js. */
export const NOTE_STYLE = `  .placing { cursor: crosshair; }
  svg .note { font-size: 12px; fill: currentColor; cursor: move; user-select: none; }
  svg .note.picked { text-decoration: underline; }
  .note-text { position: absolute; width: 14em; max-width: calc(100% - 8px); box-sizing: border-box; }`;
