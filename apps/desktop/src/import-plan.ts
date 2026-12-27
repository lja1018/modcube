import type { Candidate, Choice, Inspection } from './backend.ts';
import { NOT_PLACED, resolve, type Placing } from './place-plan.ts';

/** 불러오기 창의 한 줄 */
export interface Row {
  picked: boolean;
  name: string;
  /** 같은 이름의 스킨이 있을 때 바꿔 넣기로 했는지 */
  replace: boolean;
  /** 폴더 구조가 없는 스킨에서 파일을 어디에 넣기로 했는지 */
  placing: Placing;
}

/** Rust 의 name::key 와 같은 비교: 자모 분리와 대소문자를 구분하지 않는다 */
export const nameKey = (name: string) => name.trim().normalize('NFC').toLowerCase();

/** 스킨이 하나면 바로 고르고, 한 압축에 여러 버전이 들었으면 직접 고르게 한다 */
export function startRows({ candidates }: Inspection): Row[] {
  const picked = candidates.length === 1;
  return candidates.map((c: Candidate) => ({ picked, name: c.name, replace: false, placing: NOT_PLACED }));
}

export type Problem = 'empty' | 'twice' | 'exists';

/** 줄마다 불러오기를 막는 문제. 고르지 않은 줄은 null */
export function problems(rows: readonly Row[], existing: readonly string[]): (Problem | null)[] {
  const have = new Set(existing.map(nameKey));
  const count = new Map<string, number>();
  for (const r of rows) if (r.picked) count.set(nameKey(r.name), (count.get(nameKey(r.name)) ?? 0) + 1);
  return rows.map((r) => {
    const key = nameKey(r.name);
    if (!r.picked) return null;
    if (!key) return 'empty';
    if (count.get(key)! > 1) return 'twice';
    return have.has(key) && !r.replace ? 'exists' : null;
  });
}

export function toChoices(rows: readonly Row[], existing: readonly string[], candidates: readonly Candidate[]): Choice[] {
  const have = new Set(existing.map(nameKey));
  return rows.flatMap((r, index) =>
    r.picked
      ? [
          {
            index,
            name: r.name.trim(),
            replace: r.replace && have.has(nameKey(r.name)),
            places: resolve(candidates[index]!.loose, r.placing).places,
          },
        ]
      : [],
  );
}
