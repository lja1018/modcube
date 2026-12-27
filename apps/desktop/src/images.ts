import type { ImageConflict, Picks } from './backend.ts';

/** `ImageConflict.file` → 고른 것. `hand` 는 하나씩 직접 고른 것이라 한꺼번에 고를 때 바꾸지 않는다 */
export type ImageChoices = ReadonlyMap<string, { id: string; hand: boolean }>;

export const folderOf = (file: string) => file.slice(0, Math.max(0, file.lastIndexOf('/')));
export const nameOf = (file: string) => file.slice(file.lastIndexOf('/') + 1).replace(/\.sprite$/i, '');

/** 전에 고른 것. 그냥 둔 곳은 넣지 않아 계속 아래쪽 스킨을 따른다 */
export function savedImages(images: ImageConflict[]): ImageChoices {
  return new Map(images.flatMap(({ file, saved }) => (saved && saved.id !== null ? [[file, { id: saved.id, hand: saved.hand }] as const] : [])));
}

export const pickedOf = (image: ImageConflict, choices: ImageChoices): string => choices.get(image.file)?.id ?? image.base;

/** 이 이미지들을 바꾼 스킨을 목록 순서대로 */
export function imageSkins(images: ImageConflict[], order: string[]): string[] {
  const used = new Set(images.flatMap((i) => i.options.flatMap((o) => o.skins)));
  return [...new Set([...order, ...used])].filter((s) => used.has(s));
}

/** 같은 폴더끼리 모은다 */
export function byFolder(images: ImageConflict[]): { folder: string; images: ImageConflict[] }[] {
  const all = new Map<string, ImageConflict[]>();
  for (const i of images) {
    const folder = folderOf(i.file);
    const same = all.get(folder);
    if (same) same.push(i);
    else all.set(folder, [i]);
  }
  return [...all].map(([folder, images]) => ({ folder, images }));
}

/** 파일 이름, 폴더, 스킨 이름에서 찾는다 */
export function filterImages(images: ImageConflict[], query: string, fresh: boolean): ImageConflict[] {
  const q = query.trim().toLowerCase();
  return images.filter((i) => (!fresh || !i.saved) && [i.file, ...i.options.flatMap((o) => o.skins)].some((t) => t.toLowerCase().includes(q)));
}

/** 모두 이 스킨의 것으로. 이 스킨에 없는 이미지와 직접 고른 이미지는 그대로 둔다. `matched` 는 이미 이 스킨의 것인 곳까지 센 수 */
export function chooseImages(images: ImageConflict[], choices: ImageChoices, skin: string): { choices: ImageChoices; matched: number; kept: number } {
  const next = new Map(choices);
  let [matched, kept] = [0, 0];
  for (const i of images) {
    const option = i.options.find((o) => o.skins.includes(skin));
    if (!option) continue;
    const old = choices.get(i.file);
    if (old?.hand && old.id !== option.id) {
      kept++;
      continue;
    }
    if (!old?.hand) next.set(i.file, { id: option.id, hand: false });
    matched++;
  }
  return { choices: next, matched, kept };
}

export const toImagePicks = (choices: ImageChoices): Picks['images'] => Object.fromEntries(choices);
