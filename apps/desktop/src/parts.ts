import type { PartConflict, Picks } from './backend.ts';
import { chooseImages, nameOf, type ImageChoices } from './images.ts';

/** `keyOf` → 고른 것. `hand` 는 하나씩 직접 고른 것이라 한꺼번에 고를 때 바꾸지 않는다 */
export type PartChoices = ImageChoices;

/** 스킨이 넣은 것을 모두 넣는다는 `options` 의 `id` */
export const BOTH = 'both';

export const keyOf = (part: Pick<PartConflict, 'file' | 'at'>) => `${part.file}\n${part.at}`;
export const pickedPart = (part: PartConflict, choices: PartChoices): string => choices.get(keyOf(part))?.id ?? part.base;

/** 전에 고른 것. 그냥 둔 곳은 넣지 않아 계속 아래쪽 스킨을 따른다 */
export function savedParts(parts: PartConflict[]): PartChoices {
  return new Map(parts.flatMap((p) => (p.saved && p.saved.id !== null ? [[keyOf(p), { id: p.saved.id, hand: p.saved.hand }] as const] : [])));
}

export const chooseParts = (parts: PartConflict[], choices: PartChoices, skin: string) => chooseImages(parts, choices, skin, keyOf);

/** 모두 넣을 수 있는 곳은 모두 넣는다. 직접 고른 곳은 그대로 둔다 */
export function chooseBoth(parts: PartConflict[], choices: PartChoices): ReturnType<typeof chooseParts> {
  const next = new Map(choices);
  let [matched, kept] = [0, 0];
  for (const p of parts) {
    if (!p.options.some((o) => o.id === BOTH)) continue;
    const old = choices.get(keyOf(p));
    if (old?.hand && old.id !== BOTH) {
      kept++;
      continue;
    }
    if (!old?.hand) next.set(keyOf(p), { id: BOTH, hand: false });
    matched++;
  }
  return { choices: next, matched, kept };
}

export function filterParts(parts: PartConflict[], query: string, fresh: boolean): PartConflict[] {
  const q = query.trim().toLowerCase();
  return parts.filter(
    (p) => (!fresh || !p.saved) && [p.file, ...p.item, p.field ?? '', fieldName(p.field ?? ''), ...p.options.flatMap((o) => o.skins)].some((t) => t.toLowerCase().includes(q)),
  );
}

export function toPartPicks(parts: PartConflict[], choices: PartChoices): Picks['parts'] {
  const files: Picks['parts'] = {};
  for (const p of parts) {
    const picked = choices.get(keyOf(p));
    if (picked) (files[p.file] ??= {})[p.at] = picked;
  }
  return files;
}

const FIELDS: Record<string, string> = {
  rect: '위치와 크기', position: '위치', scale: '크기', orientation: '방향', anchor: '기준 위치', filename: '파일', color: '색', textColor: '글자색', fontColor: '글자색',
  textString: '문구', asset: '모델', inTransitionTime: '나타나는 시간', outTransitionTime: '사라지는 시간',
};
export const fieldName = (field: string) => FIELDS[field] ?? field;

type Json = null | boolean | number | string | Json[] | { [key: string]: Json };
const isObject = (v: Json): v is { [key: string]: Json } => typeof v === 'object' && v !== null && !Array.isArray(v);
const NAMES: Record<string, string> = { width: '너비', height: '높이' };

/** 안에 든 첫 파일 이름 */
function fileIn(v: Json): string | null {
  if (Array.isArray(v) || isObject(v)) {
    if (isObject(v) && typeof v.filename === 'string') return nameOf(v.filename).replace(/\.\w+$/, '');
    for (const x of Object.values(v)) {
      const found = fileIn(x);
      if (found !== null) return found;
    }
  }
  return null;
}

function short(v: Json): string {
  if (typeof v === 'number') return String(Math.round(v * 1000) / 1000);
  if (typeof v === 'boolean') return v ? '켜짐' : '꺼짐';
  if (typeof v === 'string') return v || '(빈 글자)';
  if (v === null) return '(없음)';
  const values = Object.values(v);
  if (values.length === 0) return '(비어 있음)';
  if (values.length <= 6 && values.every((x) => typeof x !== 'object')) {
    return Array.isArray(v) ? values.map(short).join(', ') : Object.entries(v).map(([k, x]) => `${NAMES[k] ?? k} ${short(x)}`).join(', ');
  }
  return fileIn(v) ?? (Array.isArray(v) ? `${values.length}개 목록` : `값 ${values.length}개`);
}

/** 고르는 칸에 보일 짧은 글 */
export function brief({ kind, value }: Pick<PartConflict['options'][number], 'kind' | 'value'>): string {
  if (kind === 'gone') return '삭제';
  if (kind === 'both') return '모두 적용';
  if (kind === 'file') return '이 스킨만 적용';
  if (value === null) return '원본 유지';
  const v = JSON.parse(value) as Json;
  return kind === 'edits' && isObject(v) ? Object.entries(v).map(([k, x]) => `${fieldName(k)}: ${short(x)}`).join(' · ') : short(v);
}

/** 색이면 CSS 색. `r`·`g`·`b` 는 0~1 이다 */
export function colorOf(value: string | null): string | null {
  const v = value === null ? null : (JSON.parse(value) as Json);
  if (v === null || !isObject(v)) return null;
  const { r, g, b, a = 1 } = v;
  if ([r, g, b, a].some((x) => typeof x !== 'number')) return null;
  return `rgb(${[r, g, b].map((x) => Math.round(Math.min(1, Math.max(0, x as number)) * 255)).join(' ')} / ${a as number})`;
}
