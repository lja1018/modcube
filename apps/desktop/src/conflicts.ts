import type { Cells, Picks, Review } from './backend.ts';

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
  /** 전에 해결한 적이 없는 충돌 */
  fresh: boolean;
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
  /** 새 충돌만 */
  fresh: boolean;
}

const plain = (text: string) => text.replace(/ÿc./gu, '').toLowerCase();

/** `saved` 는 전에 해결한 충돌. 충돌 없이 합친 곳이면 null */
export function rowsOf(files: Cells[], saved: Review['saved'] | null): Row[] {
  return files.flatMap(({ file, skins, cells }) =>
    cells.map(({ key, field, original, values }, at) => ({
      file, at, key, lang: field, original, skins, values,
      conflict: saved !== null,
      fresh: saved !== null && !saved[file]?.[at],
      base: values.findLast((v) => v !== null) ?? '',
      search: plain([key, original, ...values].filter((v) => v !== null).join('\n')),
    })),
  );
}

/** 전에 고른 것. 그냥 둔 곳은 넣지 않아 계속 아래쪽 스킨을 따른다 */
export function savedChoices(rows: Row[], saved: Review['saved']): Choices {
  const all = new Map<Row, { text: string; hand: boolean }>();
  for (const r of rows) {
    const old = saved[r.file]?.[r.at];
    if (old && old.text !== null) all.set(r, { text: old.text, hand: old.hand });
  }
  return all;
}

export const valueOf = (row: Row, skin: string): string | null => row.values[row.skins.indexOf(skin)] ?? null;
export const resultOf = (row: Row, choices: Choices): string => choices.get(row)?.text ?? row.base;

/** 고를 수 있는 것. 똑같이 바꾼 스킨끼리는 하나로 묶는다. 게임 원본이 있으면 맨 앞이다 */
export function optionsOf(row: Row): { text: string; original: boolean; skins: string[] }[] {
  const all = row.original === null ? [] : [{ text: row.original, original: true, skins: [] as string[] }];
  row.values.forEach((text, n) => {
    if (text === null) return;
    const same = all.find((o) => o.text === text);
    if (same) same.skins.push(row.skins[n]!);
    else all.push({ text, original: false, skins: [row.skins[n]!] });
  });
  return all;
}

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

export function filterRows(rows: Row[], choices: Choices, { query, file, lang, pair, fresh }: Filter): Row[] {
  const q = plain(query.trim());
  return rows.filter(
    (r) =>
      (!fresh || r.fresh) &&
      (!file || r.file === file) &&
      (!lang || r.lang === lang) &&
      (!pair || together(r, pair)) &&
      (!q || r.search.includes(q) || plain(choices.get(r)?.text ?? '').includes(q)),
  );
}

/**
 * `rows` 를 모두 이 스킨의 것으로. 이 스킨이 바꾸지 않은 곳과 직접 고른 곳은 그대로 둔다.
 * 이미 이 스킨의 글자인 곳도 골라 두어, 나중에 순서를 바꿔도 그대로다. `matched` 는 그런 곳까지 센 수
 */
export function chooseAll(rows: Row[], choices: Choices, skin: string): { choices: Choices; matched: number; kept: number } {
  const next = new Map(choices);
  let [matched, kept] = [0, 0];
  for (const r of rows) {
    const text = valueOf(r, skin);
    if (!r.conflict || text === null) continue;
    const old = choices.get(r);
    if (old?.hand && old.text !== text) {
      kept++;
      continue;
    }
    if (!old?.hand) next.set(r, { text, hand: false });
    matched++;
  }
  return { choices: next, matched, kept };
}

export function toPicks(fingerprint: string, choices: Choices): Picks {
  const files: Picks['files'] = {};
  for (const [row, { text, hand }] of choices) (files[row.file] ??= {})[row.at] = { text, hand };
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
