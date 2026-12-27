import { expect, test } from 'vitest';
import type { PartConflict } from './backend.ts';
import { BOTH, brief, chooseBoth, chooseParts, colorOf, filterParts, keyOf, pickedPart, savedParts, toPartPicks, type PartChoices } from './parts.ts';

const part = (at: number, skins: string[], both = false, saved: PartConflict['saved'] = null): PartConflict => ({
  file: 'hd/a/chest.json', at, item: ['Frame', `Item${at}`], field: 'rect', saved, base: skins.at(-1)!,
  options: [...skins.map((s) => ({ id: s, kind: 'value' as const, skins: [s], value: '1' })), ...(both ? [{ id: BOTH, kind: 'both' as const, skins: [], value: null }] : [])],
});
const none: PartChoices = new Map();
const all = [part(0, ['가', '나'], true), part(1, ['가', '나']), part(2, ['나', '다'], true, { id: '나', hand: true })];

test('같은 파일의 충돌도 따로 고르고, 고르지 않으면 아래쪽 스킨 것이다', () => {
  const choices: PartChoices = new Map([[keyOf(all[0]!), { id: '가', hand: true }]]);
  expect(all.map((p) => pickedPart(p, choices))).toEqual(['가', '나', '다']);
  expect(toPartPicks(all, choices)).toEqual({ 'hd/a/chest.json': { 0: { id: '가', hand: true } } });
});

test('한 스킨 것으로 통일해도 직접 고른 곳과 그 스킨에 없는 곳은 그대로다', () => {
  const one = chooseParts(all, none, '가');
  expect([one.matched, one.kept]).toEqual([2, 0]);
  expect(all.map((p) => pickedPart(p, one.choices))).toEqual(['가', '가', '다']);
  expect(chooseParts(all, savedParts(all), '다')).toMatchObject({ matched: 0, kept: 1 });
});

test('모두 넣기는 넣을 수 있는 곳에만 고른다', () => {
  const { choices, matched, kept } = chooseBoth(all, savedParts(all));
  expect([matched, kept]).toEqual([1, 1]);
  expect(all.map((p) => pickedPart(p, choices))).toEqual([BOTH, '나', '나']);
});

test('찾기', () => {
  expect(filterParts(all, 'item1', false)).toEqual([all[1]]);
  expect(filterParts(all, '위치와', true)).toEqual([all[0], all[1]]);
});

test('값을 짧게 보여 준다', () => {
  const value = (v: unknown) => brief({ kind: 'value', value: JSON.stringify(v) });
  expect(value({ x: 1, y: 0.70710677, width: 3 })).toBe('x 1, y 0.707, 너비 3');
  expect(value({ name: 'vfx', components: [{ filename: 'data/hd/vfx/glow.particles' }] })).toBe('glow');
  expect(value([1, 2, 3, 4, 5, 6, 7])).toBe('7개 목록');
  expect(brief({ kind: 'edits', value: '{"scale":{"y":0.4}}' })).toBe('크기: y 0.4');
  expect([brief({ kind: 'gone', value: null }), brief({ kind: 'original', value: null })]).toEqual(['삭제', '원본 유지']);
  expect(brief({ kind: 'file', value: null })).toBe('이 스킨만 적용');
});

test('색만 색칸으로 보여 준다', () => {
  expect(colorOf('{"r":1,"g":0.5,"b":0,"a":1}')).toBe('rgb(255 128 0 / 1)');
  expect([colorOf('{"x":1}'), colorOf('"r"'), colorOf(null)]).toEqual([null, null, null]);
});
