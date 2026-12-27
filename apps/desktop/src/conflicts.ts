import type { Cells, Picks } from './backend.ts';

/** 스킨이 바꾼 문구 하나의 언어 하나 */
export interface Row {
  file: string;
  /** 파일 안에서 몇 번째 충돌인지 */
  at: number;
  key: string;
  lang: string;
  original: string | null;
  /** 이 파일이 있는 스킨. `values` 와 순서가 같다 */
  skins: string[];
  /** 바꾸지 않은 스킨은 null */
  values: (string | null)[];
  /** 고르지 않으면 들어가는 글자 */
  base: string;
  /** 아니면 충돌 없이 합친 곳이라 고를 것이 없다 */
  conflict: boolean;
  /** 색 표시를 뺀 소문자. 찾기에 쓴다 */
  search: string;
}

/** `hand` 는 하나씩 직접 고르거나 쓴 것. 한꺼번에 고를 때 바꾸지 않는다 */
export type Choices = ReadonlyMap<Row, { text: string; hand: boolean }>;

export interface Filter {
  query: string;
  /** 빈 글이면 모두 */
  file: string;
  lang: string;
  /** 이 두 스킨이 함께 바꾼 곳만 */
  pair: readonly [string, string] | null;
}

const plain = (text: string) => text.replace(/ÿc./gu, '').toLowerCase();

export function rowsOf(files: Cells[], conflict: boolean): Row[] {
  return files.flatMap(({ file, skins, cells }) =>
    cells.map(({ key, field, original, values }, at) => ({
      file, at, key, lang: field, original, skins, values, conflict,
      base: values.findLast((v) => v !== null) ?? '',
      search: plain([key, original, ...values].filter((v) => v !== null).join('\n')),
    })),
  );
}

export const valueOf = (row: Row, skin: string): string | null => row.values[row.skins.indexOf(skin)] ?? null;
export const resultOf = (row: Row, choices: Choices): string => choices.get(row)?.text ?? row.base;

/** 하나라도 바꾼 스킨을 목록 순서대로 */
export function skinsOf(rows: Row[], order: string[]): string[] {
  const used = new Set<string>();
  for (const r of rows) r.values.forEach((v, n) => v !== null && used.add(r.skins[n]!));
  return [...new Set([...order, ...used])].filter((s) => used.has(s));
}

const together = (row: Row, [a, b]: readonly [string, string]) => {
  const [x, y] = [valueOf(row, a), valueOf(row, b)];
  return x !== null && y !== null && (!row.conflict || x !== y);
};

/** 충돌이 하나라도 있는 스킨 쌍 */
export function pairsOf(rows: Row[], skins: string[]): [string, string][] {
  const all = skins.flatMap((a, n) => skins.slice(n + 1).map((b): [string, string] => [a, b]));
  return all.filter((pair) => rows.some((r) => together(r, pair)));
}

export function filterRows(rows: Row[], choices: Choices, { query, file, lang, pair }: Filter): Row[] {
  const q = plain(query.trim());
  return rows.filter(
    (r) =>
      (!file || r.file === file) &&
      (!lang || r.lang === lang) &&
      (!pair || together(r, pair)) &&
      (!q || r.search.includes(q) || plain(choices.get(r)?.text ?? '').includes(q)),
  );
}

/** `rows` 를 모두 이 스킨의 것으로. 이 스킨이 바꾸지 않은 곳과 직접 고른 곳은 그대로 둔다 */
export function chooseAll(rows: Row[], choices: Choices, skin: string): { choices: Choices; changed: number; kept: number } {
  const next = new Map(choices);
  let [changed, kept] = [0, 0];
  for (const r of rows) {
    const text = valueOf(r, skin);
    if (!r.conflict || text === null || resultOf(r, choices) === text) continue;
    if (choices.get(r)?.hand) kept++;
    else {
      next.set(r, { text, hand: false });
      changed++;
    }
  }
  return { choices: next, changed, kept };
}

export function toPicks(fingerprint: string, choices: Choices): Picks {
  const files: Picks['files'] = {};
  for (const [row, { text }] of choices) if (text !== row.base) (files[row.file] ??= {})[row.at] = text;
  return { fingerprint, files };
}

/** 게임이 숫자나 이름으로 바꿔 넣는 자리 (`%d`, `%0` 등) 가 원본과 같은지 */
export function sameSlots(a: string, b: string): boolean {
  const slots = (text: string) => (text.match(/%(?:\+?\d*[dsiu]|\d+|%)/g) ?? []).sort().join(' ');
  return slots(a) === slots(b);
}

const COLORS: Record<string, string> = {
  0: '#ffffff', 1: '#ff5a5a', 2: '#2bff2b', 3: '#8080ff', 4: '#c7b377', 5: '#8a8a8a', 6: '#6a6a6a', 7: '#d0c27d', 8: '#ffa800', 9: '#ffff64', ';': '#c04dff',
};

/** 색이 바뀌는 곳마다 나눈다. 어떤 색인지 모르는 코드는 글자로 남긴다 */
export function colored(text: string): { text: string; color?: string }[] {
  const out: { text: string; color?: string }[] = [];
  let color: string | undefined;
  for (const [n, part] of text.split(/ÿc(.)/su).entries()) {
    if (n % 2 === 0) {
      if (part) out.push({ text: part, color });
    } else {
      color = COLORS[part];
      if (!color) out.push({ text: `ÿc${part}` });
    }
  }
  return out;
}
