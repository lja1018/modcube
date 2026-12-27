import type { Built } from './backend.ts';

/** 겹친 파일을 어떻게 넣었는지. 겹친 것이 없으면 빈 글 */
export function overlapText({ merged, conflicts, images, assets, overlapped }: Pick<Built, 'merged' | 'conflicts' | 'images' | 'assets' | 'overlapped'>): string {
  const picked = conflicts + images + assets;
  let text = '';
  if (merged > 0) text += ` 겹친 파일 ${merged}개를 합쳤습니다.`;
  if (picked > 0) text += ` 충돌 ${picked}개는 고른 대로 넣었습니다.`;
  if (overlapped > 0) text += ` ${text ? '나머지 ' : ''}겹친 파일 ${overlapped}개는 아래쪽 스킨 것을 넣었습니다.`;
  return text;
}
