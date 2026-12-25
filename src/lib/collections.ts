/**
 * The index in the whole order (hidden works included) that `move_to` needs to move `id` one step among the shown ones,
 * or null at the end of the list. Hidden works keep their places relative to each other.
 */
export function moveIndex(full: number[], shown: number[], id: number, step: -1 | 1): number | null {
  const neighbour = shown[shown.indexOf(id) + step];
  if (neighbour === undefined) return null;
  const rest = full.filter((x) => x !== id);
  return rest.indexOf(neighbour) + (step === 1 ? 1 : 0);
}

/** The index for `move_to` when `id` is dropped on `target`, both among the shown ones: it takes the place of the target. */
export function dropIndex(full: number[], shown: number[], id: number, target: number): number {
  const rest = full.filter((x) => x !== id);
  return rest.indexOf(target) + (shown.indexOf(id) < shown.indexOf(target) ? 1 : 0);
}
