import { expect, test } from 'vitest';
import { overlapText } from './built-text.ts';

test('겹친 파일을 어떻게 넣었는지 알린다', () => {
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, assets: 0, overlapped: 0 })).toBe('');
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, assets: 0, overlapped: 2 })).toBe(' · 아래쪽 스킨 적용 2');
  expect(overlapText({ merged: 1, conflicts: 0, images: 0, assets: 0, overlapped: 0 })).toBe(' · 병합 1');
  expect(overlapText({ merged: 3, conflicts: 5, images: 33, assets: 2, overlapped: 2 })).toBe(' · 병합 3 · 충돌 40 · 아래쪽 스킨 적용 2');
  expect(overlapText({ merged: 0, conflicts: 0, images: 33, assets: 0, overlapped: 1 })).toBe(' · 충돌 33 · 아래쪽 스킨 적용 1');
});
