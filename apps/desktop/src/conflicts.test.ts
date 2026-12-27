import { expect, test } from 'vitest';
import type { Cells } from './backend.ts';
import { chooseAll, colored, filterRows, optionsOf, pairsOf, resultOf, rowsOf, sameSlots, savedChoices, skinsOf, toPicks, type Choices } from './conflicts.ts';

const cell = (key: string, values: (string | null)[], field = 'koKR') => ({ key, field, original: '원본', values });
const files: Cells[] = [
  { file: 'a.json', skins: ['가', '나', '다'], cells: [cell('sword', ['ÿc4검', '칼', null]), cell('axe', ['도끼', '도끼', '엑스']), cell('bow', [null, '활', 'Bow'], 'enUS')] },
  { file: 'b.json', skins: ['나', '다'], cells: [cell('rune', ['룬', '룬!'])] },
];
const rows = rowsOf(files, {});
const none: Choices = new Map();
const all = { query: '', file: '', lang: '', pair: null, fresh: false };
const keys = (filter: object, choices = none) => filterRows(rows, choices, { ...all, ...filter }).map((r) => r.key);

test('고르지 않으면 가장 아래쪽에서 바꾼 스킨의 글자다', () => {
  expect(rows.map((r) => resultOf(r, none))).toEqual(['칼', '엑스', 'Bow', '룬!']);
});

test('똑같이 바꾼 스킨은 묶고, 바꾸지 않은 스킨은 뺀다', () => {
  expect(optionsOf(rows[1]!)).toEqual([
    { text: '원본', original: true, skins: [] },
    { text: '도끼', original: false, skins: ['가', '나'] },
    { text: '엑스', original: false, skins: ['다'] },
  ]);
  expect(optionsOf({ ...rows[0]!, original: null }).map((o) => o.skins)).toEqual([['가'], ['나']]);
});

test('찾기와 거르기', () => {
  expect(keys({ query: ' 4검' })).toEqual([]);
  expect(keys({ query: 'BOW' })).toEqual(['bow']);
  expect(keys({ query: '검' })).toEqual(['sword']);
  expect(keys({ file: 'a.json', lang: 'koKR' })).toEqual(['sword', 'axe']);
  expect(keys({ query: '직접' }, new Map([[rows[3]!, { text: '직접 씀', hand: true }]]))).toEqual(['rune']);
});

test('두 스킨끼리 충돌한 곳만 본다', () => {
  expect(skinsOf(rows, ['다', '없음', '가', '나'])).toEqual(['다', '가', '나']);
  expect(pairsOf(rows, ['가', '나', '다'])).toEqual([['가', '나'], ['가', '다'], ['나', '다']]);
  expect(keys({ pair: ['가', '나'] })).toEqual(['sword']);
  expect(keys({ pair: ['나', '다'] })).toEqual(['axe', 'bow', 'rune']);
});

test('한꺼번에 골라도 직접 고른 것과 그 스킨이 바꾸지 않은 곳은 그대로다', () => {
  const hand: Choices = new Map([[rows[1]!, { text: '직접', hand: true }]]);
  const got = chooseAll(rows, hand, '가');
  expect([got.matched, got.kept]).toEqual([1, 1]);
  expect(rows.map((r) => resultOf(r, got.choices))).toEqual(['ÿc4검', '직접', 'Bow', '룬!']);
  expect(hand.size).toBe(1);
  expect(toPicks('f', got.choices)).toEqual({ fingerprint: 'f', files: { 'a.json': { 0: { text: 'ÿc4검', hand: false }, 1: { text: '직접', hand: true } } } });
});

test('아래쪽 스킨과 같은 글자도 고른 것으로 남긴다', () => {
  expect(toPicks('f', new Map([[rows[0]!, { text: '칼', hand: true }]])).files).toEqual({ 'a.json': { 0: { text: '칼', hand: true } } });
  const got = chooseAll(rows, none, '나');
  expect(got.matched).toBe(4);
  expect(got.choices.get(rows[0]!)).toEqual({ text: '칼', hand: false });
});

test('전에 해결한 것을 채우고 새 충돌을 가려낸다', () => {
  const saved = { 'a.json': { 0: { text: 'ÿc4검', hand: true }, 1: { text: null, hand: false } } };
  const again = rowsOf(files, saved);
  expect(again.map((r) => r.fresh)).toEqual([false, false, true, true]);
  const choices = savedChoices(again, saved);
  expect([...choices]).toEqual([[again[0], { text: 'ÿc4검', hand: true }]]);
  expect(filterRows(again, choices, { ...all, fresh: true }).map((r) => r.key)).toEqual(['bow', 'rune']);
  expect(rowsOf(files, null).some((r) => r.fresh || r.conflict)).toBe(false);
});

test('바꿔 넣는 자리가 같은지 본다', () => {
  expect(sameSlots('%d%% 증가', '증가 %d%%')).toBe(true);
  expect(sameSlots('%0의 %1', '%0의')).toBe(false);
  expect(sameSlots('+%d', '+%s')).toBe(false);
});

test('색을 나누고 모르는 색은 코드를 남긴다', () => {
  expect(colored('검ÿc1빨강ÿcU?')).toEqual([{ text: '검', color: undefined }, { text: '빨강', color: '#ff5a5a' }, { text: 'ÿcU' }, { text: '?', color: undefined }]);
});
