import { expect, test } from 'vitest';
import { overlapText } from './built-text.ts';

test('겹친 파일을 어떻게 넣었는지 알린다', () => {
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, overlapped: 0 })).toBe('');
  expect(overlapText({ merged: 0, conflicts: 0, images: 0, overlapped: 2 })).toBe(' 겹친 파일 2개는 아래쪽 스킨의 것을 넣었습니다.');
  expect(overlapText({ merged: 1, conflicts: 0, images: 0, overlapped: 0 })).toBe(' 겹친 글자 파일 1개는 스킨마다 바꾼 곳을 합쳤습니다.');
  expect(overlapText({ merged: 3, conflicts: 5, images: 0, overlapped: 2 })).toBe(
    ' 겹친 글자 파일 3개는 스킨마다 바꾼 곳을 합쳤습니다. 충돌한 5곳에는 고른 것을 넣었습니다. 그 밖에 겹친 파일 2개는 아래쪽 스킨의 것을 넣었습니다.',
  );
  expect(overlapText({ merged: 0, conflicts: 0, images: 33, overlapped: 1 })).toBe(' 충돌한 이미지 33개에는 고른 것을 넣었습니다. 그 밖에 겹친 파일 1개는 아래쪽 스킨의 것을 넣었습니다.');
});
