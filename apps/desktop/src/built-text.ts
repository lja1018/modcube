import type { Built } from './backend.ts';

/** 겹친 파일을 어떻게 넣었는지. 겹친 것이 없으면 빈 글 */
export function overlapText({ merged, conflicts, overlapped }: Pick<Built, 'merged' | 'conflicts' | 'overlapped'>): string {
  let text = '';
  if (merged > 0) {
    text += ` 겹친 글자 파일 ${merged}개는 스킨마다 바꾼 곳을 합쳤습니다.`;
    if (conflicts > 0) text += ` 같은 곳을 서로 다르게 바꾼 ${conflicts}곳은 아래쪽 스킨의 것을 넣었습니다.`;
  }
  if (overlapped > 0) text += `${merged > 0 ? ' 그 밖에' : ''} 겹친 파일 ${overlapped}개는 아래쪽 스킨의 것을 넣었습니다.`;
  return text;
}
