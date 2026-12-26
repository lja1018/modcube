export function moved<T>(list: readonly T[], from: number, to: number): T[] {
  const out = [...list];
  out.splice(to, 0, ...out.splice(from, 1));
  return out;
}

/** 끌고 있는 높이 `y` 에 놓으면 몇 번째 자리가 되는지. `middles` 는 각 행의 가운데 높이 */
export function dropIndex(middles: readonly number[], from: number, y: number): number {
  const gap = middles.filter((m) => m < y).length;
  return gap > from ? gap - 1 : gap;
}
