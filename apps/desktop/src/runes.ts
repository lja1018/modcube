import type { CustomSound } from './backend.ts';

/** 1번부터 33번까지 */
export const RUNES = '엘 엘드 티르 네프 에드 아이드 탈 랄 오르트 주울 앰 솔 샤엘 돌 헬 이오 룸 코 팔 렘 풀 우움 말 이스트 굴 벡스 오움 로 수르 베르 자 참 조드'.split(' ');

export const runeName = (rune: number) => `${rune}번 ${RUNES[rune - 1]}`;
export const rangeText = (from: number, to: number) => (from === to ? `${from}번` : `${from}~${to}번`);

/** 룬마다 어느 소리가 나는지. 범위가 겹치면 아래쪽 줄의 것이다 */
export const soundOf = (sounds: CustomSound[], rune: number): CustomSound | undefined => sounds.findLast((s) => s.from <= rune && rune <= s.to);

/** 새 소리를 넣을 범위. 아직 소리가 없는 첫 구간이고, 다 찼으면 맨 끝 룬 하나 */
export function freeRange(sounds: CustomSound[]): { from: number; to: number } {
  const free = RUNES.map((_, n) => n + 1).filter((r) => !soundOf(sounds, r));
  const from = free[0];
  if (from === undefined) return { from: RUNES.length, to: RUNES.length };
  let to = from;
  while (free.includes(to + 1)) to++;
  return { from, to };
}
