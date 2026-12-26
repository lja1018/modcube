import { expect, test } from 'vitest';
import { cleanFolder, NOT_PLACED, resolve, sortOut } from './place-plan.ts';

const file = (name: string, ...folders: string[]) => ({ name, folders });

test('자리가 하나면 바로 넣고, 게임에 없는 이름은 뺀다', () => {
  const got = resolve([file('a.json', 'hd/x'), file('새그림.sprite')], NOT_PLACED);
  expect(got).toEqual({ places: ['hd/x', null], clashes: [], wrong: [], left: 0 });
});

test('후보가 같은 파일은 한 번에 고르고, 묶음째 뺄 수 있다', () => {
  const loose = [file('a.json', 'hd/x', 'hd/y'), file('b.json', 'hd/x', 'hd/y'), file('c.json', 'hd/x', 'hd/z')];
  const [first, second] = sortOut(loose).groups;
  expect(first!.files).toEqual([0, 1]);
  expect(resolve(loose, NOT_PLACED).left).toBe(2);
  const picks = { [first!.key]: 'hd/y', [second!.key]: null };
  expect(resolve(loose, { ...NOT_PLACED, picks })).toMatchObject({ places: ['hd/y', 'hd/y', null], left: 0 });
});

test('적은 폴더를 정리하고, 게임 폴더가 아니면 알린다', () => {
  expect(cleanFolder(' Data\\HD\\global/ui/ ')).toBe('hd/global/ui');
  expect(cleanFolder('  ')).toBe('');
  expect(cleanFolder('data')).toBe(null);
  const loose = [file('a.sprite'), file('b.sprite')];
  expect(resolve(loose, { ...NOT_PLACED, typed: { 0: 'ui', 1: 'HD/ui' } })).toMatchObject({ places: [null, 'hd/ui'], wrong: [0] });
});

test('같은 자리로 가는 파일은 받은 폴더별로 한 번에 고른다', () => {
  const loose = ['1번/a.json', '1번/b.json', '2번/A.json', '2번/b.json'].map((n) => file(n, 'hd/x'));
  const { clashes, left } = resolve(loose, NOT_PLACED);
  expect(clashes).toHaveLength(1);
  expect(clashes[0]).toMatchObject({ from: ['1번', '2번'], spots: [{ files: [0, 2] }, { files: [1, 3] }] });
  expect(left).toBe(1);
  const done = resolve(loose, { ...NOT_PLACED, keeps: { [clashes[0]!.key]: 1 } });
  expect(done).toMatchObject({ places: [null, null, 'hd/x', 'hd/x'], left: 0 });
});

test('폴더를 고른 뒤에 새로 겹치면 다시 묻는다', () => {
  const loose = [file('1번/a.json', 'hd/x'), file('2번/a.json', 'hd/x', 'hd/y')];
  const key = sortOut(loose).groups[0]!.key;
  expect(resolve(loose, { ...NOT_PLACED, picks: { [key]: 'hd/y' } }).left).toBe(0);
  expect(resolve(loose, { ...NOT_PLACED, picks: { [key]: 'hd/x' } }).left).toBe(1);
});
