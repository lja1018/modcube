import { expect, test } from 'vitest';
import { between, dropIndex, moved } from './order.ts';

const pick = (...names: string[]) => (x: string) => names.includes(x);

test('옮긴 뒤의 자리로 이동한다', () => {
  expect(moved(['a', 'b', 'c'], pick('a'), 2)).toEqual(['b', 'c', 'a']);
  expect(moved(['a', 'b', 'c'], pick('c'), 0)).toEqual(['c', 'a', 'b']);
});

test('떨어져 있어도 순서대로 한데 모은다', () => {
  expect(moved(['a', 'b', 'c', 'd', 'e'], pick('e', 'b'), 0)).toEqual(['b', 'e', 'a', 'c', 'd']);
  expect(moved(['a', 'b', 'c', 'd', 'e'], pick('a', 'c'), 2)).toEqual(['b', 'd', 'a', 'c', 'e']);
  expect(moved(['a', 'b'], pick('a', 'b'), 0)).toEqual(['a', 'b']);
});

test('놓을 자리는 옮기지 않는 행만 센다', () => {
  expect(dropIndex([10, 50, 70], 0)).toBe(0);
  expect(dropIndex([10, 50, 70], 45)).toBe(1);
  expect(dropIndex([10, 50, 70], 999)).toBe(3);
});

test('위로 끌어도 사이를 모두 고른다', () => {
  expect(between(['a', 'b', 'c', 'd'], 1, 2)).toEqual(['b', 'c']);
  expect(between(['a', 'b', 'c', 'd'], 3, 1)).toEqual(['b', 'c', 'd']);
  expect(between(['a', 'b'], 1, 1)).toEqual(['b']);
});
