import { expect, test } from 'vitest';
import type { Inspection } from './backend.ts';
import { NOT_PLACED } from './place-plan.ts';
import { problems, startRows, toChoices, type Row } from './import-plan.ts';

const row = (name: string, more: Partial<Row> = {}): Row => ({ picked: true, name, replace: false, placing: NOT_PLACED, ...more });
const inspection = (names: string[]): Inspection => ({
  id: 1,
  source: 'a.zip',
  candidates: names.map((name) => ({ name, location: '', description: '', files: 1, exists: false, loose: [] })),
  skipped: [],
  stray: 0,
  needsGame: false,
});

test('여러 버전이 들었을 때만 고르지 않은 채로 시작한다', () => {
  expect(startRows(inspection(['a'])).map((r) => r.picked)).toEqual([true]);
  expect(startRows(inspection(['a', 'b'])).map((r) => r.picked)).toEqual([false, false]);
});

test('고른 줄의 이름 문제만 알린다', () => {
  const rows = [row(' '), row('룬'), row('룬 '.normalize('NFD')), row('ABC'), row('abc', { picked: false }), row('새것')];
  expect(problems(rows, ['abc'])).toEqual(['empty', 'twice', 'twice', 'exists', null, null]);
  expect(problems([row('ABC', { replace: true })], ['abc'])).toEqual([null]);
});

test('교체는 같은 이름이 있을 때만 보낸다', () => {
  const rows = [row('a', { picked: false }), row(' b ', { replace: true }), row('c', { replace: true })];
  expect(toChoices(rows, ['c'], inspection(['a', 'b', 'c']).candidates)).toEqual([
    { index: 1, name: 'b', replace: false, places: [] },
    { index: 2, name: 'c', replace: true, places: [] },
  ]);
});
