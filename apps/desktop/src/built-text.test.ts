import { expect, test } from 'vitest';
import { overlapText } from './built-text.ts';

test('겹친 파일을 어떻게 넣었는지 알린다', () => {
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, assets: 0, overlapped: 0 })).toBe('');
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, assets: 0, overlapped: 2 })).toBe(' 파일 2개는 아래쪽 스킨으로 적용.');
  expect(overlapText({ merged: 1, conflicts: 0, images: 0, assets: 0, overlapped: 0 })).toBe(' 파일 1개 병합.');
  expect(overlapText({ merged: 3, conflicts: 5, images: 33, assets: 2, overlapped: 2 })).toBe(' 파일 3개 병합. 충돌 40개 해결. 파일 2개는 아래쪽 스킨으로 적용.');
  expect(overlapText({ merged: 0, conflicts: 0, images: 33, assets: 0, overlapped: 1 })).toBe(' 충돌 33개 해결. 파일 1개는 아래쪽 스킨으로 적용.');
});
