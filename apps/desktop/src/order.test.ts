import { expect, test } from 'vitest';
import { dropIndex, moved } from './order.ts';

test('옮긴 뒤의 자리로 이동한다', () => {
  expect(moved(['a', 'b', 'c'], 0, 2)).toEqual(['b', 'c', 'a']);
  expect(moved(['a', 'b', 'c'], 2, 0)).toEqual(['c', 'a', 'b']);
});

test('놓을 자리는 자기 자신을 뺀 자리다', () => {
  const middles = [10, 30, 50, 70];
  expect(dropIndex(middles, 1, 0)).toBe(0);
  expect(dropIndex(middles, 1, 25)).toBe(1);
  expect(dropIndex(middles, 1, 45)).toBe(1);
  expect(dropIndex(middles, 1, 55)).toBe(2);
  expect(dropIndex(middles, 1, 999)).toBe(3);
  expect(dropIndex(middles, 0, 5)).toBe(0);
});
