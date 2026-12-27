import { expect, test } from 'vitest';
import { overlapText } from './built-text.ts';

test('겹친 파일을 어떻게 넣었는지 알린다', () => {
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, assets: 0, overlapped: 0 })).toBe('');
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, assets: 0, overlapped: 2 })).toBe(' 겹친 파일 2개는 아래쪽 스킨 것을 넣었습니다.');
  expect(overlapText({ merged: 1, conflicts: 0, images: 0, assets: 0, overlapped: 0 })).toBe(' 겹친 파일 1개를 합쳤습니다.');
  expect(overlapText({ merged: 3, conflicts: 5, images: 33, assets: 2, overlapped: 2 })).toBe(' 겹친 파일 3개를 합쳤습니다. 충돌 40개는 고른 대로 넣었습니다. 나머지 겹친 파일 2개는 아래쪽 스킨 것을 넣었습니다.');
  expect(overlapText({ merged: 0, conflicts: 0, images: 33, assets: 0, overlapped: 1 })).toBe(' 충돌 33개는 고른 대로 넣었습니다. 나머지 겹친 파일 1개는 아래쪽 스킨 것을 넣었습니다.');
});
