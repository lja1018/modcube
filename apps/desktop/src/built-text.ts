import type { Built } from './backend.ts';

/** 겹친 파일을 어떻게 넣었는지. 겹친 것이 없으면 빈 글 */
export function overlapText({ merged, conflicts, images, overlapped }: Pick<Built, 'merged' | 'conflicts' | 'images' | 'overlapped'>): string {
  let text = '';
  if (merged > 0) {
    text += ` 겹친 글자 파일 ${merged}개는 스킨마다 바꾼 곳을 합쳤습니다.`;
    if (conflicts > 0) text += ` 충돌한 ${conflicts}곳에는 고른 것을 넣었습니다.`;
  }
  if (images > 0) text += ` 충돌한 이미지 ${images}개에는 고른 것을 넣었습니다.`;
  if (overlapped > 0) text += `${merged + images > 0 ? ' 그 밖에' : ''} 겹친 파일 ${overlapped}개는 아래쪽 스킨의 것을 넣었습니다.`;
  return text;
}
