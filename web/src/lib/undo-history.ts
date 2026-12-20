export interface HistoryStep<T> {
  past: T[];
  future: T[];
  /** The snapshot to restore into the editor. */
  restored: T;
}

/**
 * Moves one step back. `current` is passed in rather than read later from a ref: React may run
 * state updaters after the restore has already replaced the live layout, which would push the
 * restored snapshot onto the redo stack instead of the layout being undone.
 */
export function undoStep<T>(past: T[], future: T[], current: T, limit: number): HistoryStep<T> | null {
  if (past.length === 0) return null;
  return {
    past: past.slice(0, -1),
    future: [current, ...future.slice(0, limit - 1)],
    restored: past[past.length - 1],
  };
}

/** Moves one step forward; the mirror of {@link undoStep}. */
export function redoStep<T>(past: T[], future: T[], current: T, limit: number): HistoryStep<T> | null {
  if (future.length === 0) return null;
  return {
    past: [...past.slice(-(limit - 1)), current],
    future: future.slice(1),
    restored: future[0],
  };
}
