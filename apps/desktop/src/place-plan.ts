import type { Loose } from './backend.ts';

/** 폴더 없이 받은 파일을 어디에 넣을지 사용자가 정한 것 */
export interface Placing {
  /** 자리가 여럿인 묶음마다 고른 폴더. null 은 묶음째 빼기, 없으면 아직 안 고름 */
  picks: Record<string, string | null>;
  /** 게임에 없는 파일(번호)마다 직접 적은 폴더. 비었으면 뺀다 */
  typed: Record<number, string>;
  /** 같은 자리로 가는 파일들의 묶음마다 몇 번째 폴더의 것을 쓸지 */
  keeps: Record<string, number>;
}

export const NOT_PLACED: Placing = { picks: {}, typed: {}, keeps: {} };

/** 들어갈 수 있는 자리가 똑같은 파일들. 한 번에 고른다 */
export interface Group {
  key: string;
  folders: string[];
  files: number[];
}

/** 같은 자리로 가는 파일들. 받은 폴더가 같은 것끼리 모아 한 번에 고른다 */
export interface Clash {
  key: string;
  /** 겹치는 파일들이 들어 있던 폴더 */
  from: string[];
  /** 자리마다 겹치는 파일. `from` 과 같은 순서 */
  spots: { to: string; files: number[] }[];
}

const split = (path: string): [folder: string, file: string] => {
  const i = path.lastIndexOf('/');
  return [path.slice(0, Math.max(i, 0)), path.slice(i + 1)];
};

/** Rust 의 place::folder 와 같은 정리. 비었으면 빈 글자, 게임 폴더로 시작하지 않으면 null */
export function cleanFolder(raw: string): string | null {
  const parts = raw.toLowerCase().split(/[/\\]/).map((p) => p.trim()).filter(Boolean);
  if (parts[0] === 'data') parts.shift();
  else if (parts.length === 0) return '';
  return ['hd', 'global', 'local'].includes(parts[0] ?? '') ? parts.join('/') : null;
}

/** 자리를 고를 묶음과, 자리가 하나뿐인 파일, 게임에 없는 파일 */
export function sortOut(loose: readonly Loose[]) {
  const groups = new Map<string, Group>();
  const sure: number[] = [];
  const unknown: number[] = [];
  loose.forEach(({ folders }, i) => {
    if (folders.length === 0) unknown.push(i);
    else if (folders.length === 1) sure.push(i);
    else {
      const key = folders.join('\n');
      const group = groups.get(key);
      if (group) group.files.push(i);
      else groups.set(key, { key, folders, files: [i] });
    }
  });
  return { sure, groups: [...groups.values()], unknown };
}

export interface Resolved {
  /** 파일마다 넣을 폴더. 빼는 파일은 null */
  places: (string | null)[];
  clashes: Clash[];
  /** 적은 폴더가 게임 폴더로 시작하지 않는 파일 */
  wrong: number[];
  /** 아직 고르지 않은 것의 수 */
  left: number;
}

export function resolve(loose: readonly Loose[], { picks, typed, keeps }: Placing): Resolved {
  const wrong: number[] = [];
  let left = 0;
  const { groups } = sortOut(loose);
  for (const g of groups) if (picks[g.key] === undefined) left++;
  const places = loose.map(({ folders }, i) => {
    if (folders.length === 1) return folders[0]!;
    if (folders.length > 1) return picks[folders.join('\n')] ?? null;
    const folder = cleanFolder(typed[i] ?? '');
    if (folder === null) wrong.push(i);
    return folder || null;
  });

  const spots = new Map<string, number[]>();
  places.forEach((folder, i) => {
    if (folder === null) return;
    const to = `${folder}/${split(loose[i]!.name)[1].normalize('NFC').toLowerCase()}`;
    spots.set(to, [...(spots.get(to) ?? []), i]);
  });
  const clashes = new Map<string, Clash>();
  for (const [to, files] of spots) {
    if (files.length < 2) continue;
    const from = files.map((i) => split(loose[i]!.name)[0]);
    const key = from.join('\n');
    const clash = clashes.get(key) ?? { key, from, spots: [] };
    clash.spots.push({ to, files });
    clashes.set(key, clash);
    const keep = keeps[key];
    if (keep === undefined) continue;
    files.forEach((file, n) => {
      if (n !== keep) places[file] = null;
    });
  }
  for (const key of clashes.keys()) if (keeps[key] === undefined) left++;
  return { places, clashes: [...clashes.values()], wrong, left };
}
