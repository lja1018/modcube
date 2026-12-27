import { expect, test } from 'vitest';
import type { ImageConflict } from './backend.ts';
import { byFolder, chooseImages, filterImages, imageSkins, nameOf, pickedOf, savedImages, type ImageChoices } from './images.ts';

const image = (file: string, options: [string, string[]][], saved: ImageConflict['saved'] = null): ImageConflict => ({
  file, saved, options: options.map(([id, skins]) => ({ id, skins, bytes: 1 })), base: options.at(-1)![0],
});
const zod = image('ui/rune/zod_rune.sprite', [['1', ['가', '다']], ['2', ['나']]]);
const ohm = image('ui/rune/ohm_rune.sprite', [['3', ['가']], ['4', ['나']]], { id: '3', hand: true });
const bg = image('ui/panel/bg.sprite', [['5', ['나']], ['6', ['다']]], { id: null, hand: false });
const all = [zod, ohm, bg];
const none: ImageChoices = new Map();

test('고르지 않으면 가장 아래쪽 스킨의 이미지다', () => {
  expect(all.map((i) => pickedOf(i, none))).toEqual(['2', '4', '6']);
});

test('전에 고른 것만 채우고 그냥 둔 곳은 비워 둔다', () => {
  expect([...savedImages(all)]).toEqual([[ohm.file, { id: '3', hand: true }]]);
});

test('폴더끼리 모으고 스킨은 목록 순서를 따른다', () => {
  expect(byFolder(all).map((f) => [f.folder, f.images.length])).toEqual([['ui/rune', 2], ['ui/panel', 1]]);
  expect(imageSkins([zod, ohm], ['나', '라', '가', '다'])).toEqual(['나', '가', '다']);
  expect(nameOf(zod.file)).toBe('zod_rune');
});

test('찾기와 새 충돌만 보기', () => {
  expect(filterImages(all, ' ZOD ', false)).toEqual([zod]);
  expect(filterImages(all, '다', false)).toEqual([zod, bg]);
  expect(filterImages(all, '', true)).toEqual([zod]);
});

test('한꺼번에 골라도 직접 고른 이미지와 그 스킨에 없는 이미지는 그대로다', () => {
  const { choices, matched, kept } = chooseImages(all, savedImages(all), '나');
  expect([matched, kept]).toEqual([2, 1]);
  expect(all.map((i) => pickedOf(i, choices))).toEqual(['2', '3', '5']);
  expect(chooseImages([bg], none, '가')).toEqual({ choices: none, matched: 0, kept: 0 });
});
