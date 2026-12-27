import type { Built } from './backend.ts';

/** 겹친 파일을 어떻게 넣었는지. 겹친 것이 없으면 빈 글 */
export function overlapText({ merged, conflicts, images, assets, overlapped }: Pick<Built, 'merged' | 'conflicts' | 'images' | 'assets' | 'overlapped'>): string {
  const picked = conflicts + images + assets;
  let text = '';
  if (merged > 0) text += ` · 병합 ${merged}`;
  if (picked > 0) text += ` · 충돌 ${picked}`;
  if (overlapped > 0) text += ` · 아래쪽 스킨 적용 ${overlapped}`;
  return text;
}
