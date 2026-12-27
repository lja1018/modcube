import { expect, test } from 'vitest';
import type { Group, Part } from './backend.ts';
import { findParts, withOut } from './contents.ts';

const part = (id: string, word: Part['word'] = null): Part => ({ id, name: id, kind: word ? 'word' : 'file', word, added: false, out: false });
const groups: Group[] = [
  { name: '상자', parts: [part('wood'), part('large')] },
  { name: '문구', parts: [part('hp1', { original: '치유 물약', text: 'ÿc1빨간 ÿc2물약' }), part('mp1', { original: null, text: 'MP' })] },
];
const ids = (found: Group[]) => found.map((g) => g.parts.map((p) => p.id));

test('종류 이름, 파일 이름, 원래 글자, 색을 뺀 스킨 글자에서 찾는다', () => {
  expect(ids(findParts(groups, ' '))).toEqual([['wood', 'large'], ['hp1', 'mp1']]);
  expect(ids(findParts(groups, '상자'))).toEqual([['wood', 'large']]);
  expect(ids(findParts(groups, 'WOOD'))).toEqual([['wood']]);
  expect(ids(findParts(groups, '치유'))).toEqual([['hp1']]);
  expect(ids(findParts(groups, '빨간 물약'))).toEqual([['hp1']]);
  expect(findParts(groups, '없는 것')).toEqual([]);
});

test('고른 것만 빼고 다시 넣는다', () => {
  const some = withOut(groups, new Set(['large', 'hp1']), true);
  expect(some.map((g) => g.parts.map((p) => p.out))).toEqual([[false, true], [true, false]]);
  expect(withOut(some, new Set(['large', 'hp1']), false)).toEqual(groups);
});
