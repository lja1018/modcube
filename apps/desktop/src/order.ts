/** `picked` 를 한데 모아 옮긴다. `to` 는 나머지 중 몇 개가 그 위에 오는지 */
export function moved<T>(list: readonly T[], picked: (item: T) => boolean, to: number): T[] {
  return list.filter((x) => !picked(x)).toSpliced(to, 0, ...list.filter(picked));
}

/** 끌고 있는 높이 `y` 에 놓으면 `moved` 의 `to` 가 얼마인지. `middles` 는 옮기지 않는 행의 가운데 높이 */
export function dropIndex(middles: readonly number[], y: number): number {
  return middles.filter((m) => m < y).length;
}

/** `a` 와 `b` 사이. 둘 다 들어가고, 어느 쪽이 앞이어도 된다 */
export function between<T>(list: readonly T[], a: number, b: number): T[] {
  return list.slice(Math.min(a, b), Math.max(a, b) + 1);
}
