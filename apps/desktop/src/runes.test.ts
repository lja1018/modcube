import { expect, test } from 'vitest';
import { freeRange, rangeText, runeName, RUNES, soundOf } from './runes.ts';

const sound = (id: string, from: number, to: number) => ({ id, name: `${id}.flac`, from, to });

test('룬은 33개이고 1번부터 센다', () => {
  expect(RUNES.length).toBe(33);
  expect([runeName(1), runeName(33)]).toEqual(['1번 엘', '33번 조드']);
  expect([rangeText(1, 20), rangeText(5, 5)]).toEqual(['1~20번', '5번']);
});

test('범위가 겹치면 아래쪽 줄의 소리가 난다', () => {
  const sounds = [sound('가', 1, 33), sound('나', 21, 25)];
  expect([1, 21, 25, 26].map((r) => soundOf(sounds, r)?.id)).toEqual(['가', '나', '나', '가']);
  expect(soundOf([sound('나', 21, 25)], 1)).toBeUndefined();
});

test('새 소리는 비어 있는 첫 구간에 넣는다', () => {
  expect(freeRange([])).toEqual({ from: 1, to: 33 });
  expect(freeRange([sound('가', 1, 20)])).toEqual({ from: 21, to: 33 });
  expect(freeRange([sound('가', 1, 5), sound('나', 10, 33)])).toEqual({ from: 6, to: 9 });
  expect(freeRange([sound('가', 1, 33)])).toEqual({ from: 33, to: 33 });
});
