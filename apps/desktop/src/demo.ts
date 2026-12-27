import type { AssetConflict, Backend, Candidate, Cells, Contents, Custom, ImageConflict, ModStatus, Originals, Part, PartConflict, Picture, Review, Skin } from './backend.ts';
import { moved } from './order.ts';
import { runeName, soundOf } from './runes.ts';

/** 브라우저에서 화면만 볼 때 쓰는 가짜 보관함. 개발 서버에서만 불러온다 */
const skin = (name: string, enabled: boolean, description: string, files: number, hasImage = false): Skin => ({
  name, enabled, description, files, hasImage, overlaps: [], trimmed: false,
});

let skins: Skin[] = [
  skin('여러 가지 바꾸기', true, '룬, 상자, 나무, 문구를 한꺼번에 바꿉니다', 523),
  skin('아이템 빛기둥', true, '떨어진 아이템에 빛기둥을 세웁니다', 12, true),
  skin('아이템 이름 색칠', true, '아이템 이름에 색을 넣습니다', 4),
  skin('아주 긴 이름을 가진 스킨이 표에서 어떻게 보이는지 확인하는 예시 (부적, 보석, 키, 룬)', false, '설명도 아주 길어서 한 줄에 다 들어가지 않는 경우를 확인합니다. 줄임표로 잘리고 마우스를 올리면 전체가 보여야 합니다', 625),
  skin('영어 이름으로 바꾸기', true, '아이템 이름을 영어로 바꿉니다', 5),
  skin('짧은 이름', true, '물약과 두루마리 이름을 줄입니다', 6),
  skin('별표 붙이기', true, '물약 이름 앞에 별표를 붙입니다', 7),
  skin('효과 적어 두기', true, '물약 이름에 효과를 적습니다', 8),
  skin('옛날 이름', true, '물약을 옛날 이름으로 바꿉니다', 9),
  skin('룬 이미지 보라색으로', true, '룬 이미지를 보라색으로 바꿉니다', 20),
  skin('룬 이미지 붉은색으로', true, '룬 이미지를 붉은색으로 바꿉니다', 21),
  skin('룬 이미지에 번호 크게', true, '앞쪽 룬 이미지에 번호를 크게 넣습니다', 22),
  skin('캐릭터 버튼 파란색으로', true, '캐릭터 버튼 이미지를 파란색으로 바꿉니다', 23),
  skin('캐릭터 버튼 초록색으로', true, '캐릭터 버튼 이미지를 초록색으로 바꿉니다', 24),
  skin('상자에 빛기둥', true, '상자와 관에 빛기둥을 세웁니다', 30),
  skin('상자 반짝이게', true, '상자와 관을 반짝이게 합니다', 31),
  skin('기둥 낮추기', true, '시야를 가리는 기둥을 낮춥니다', 32),
  skin('기둥 없애기', true, '시야를 가리는 기둥을 없앱니다', 33),
  skin('큰 버튼', true, '난이도 고르는 버튼을 키웁니다', 34),
  skin('룬 소리 화려하게', true, '1~20번 룬과 21~33번 룬의 소리를 다르게 바꾸고 글꼴도 바꿉니다', 40),
  skin('룬 소리 조용하게', true, '높은 룬의 소리를 조용하게 바꿉니다', 41),
  skin('빈 스킨', false, '', 0),
];

const candidate = (name: string, location: string): Candidate => ({
  name, location, description: '', files: 3, exists: skins.some((s) => s.name === name), loose: [],
});

/** 폴더 없이 파일만 든 스킨. 자리가 하나, 여럿, 없음, 겹침이 모두 나온다 */
const loose = (): Candidate => {
  const files = [
    ...['armor.txt', 'weapons.txt', 'misc.txt'].map((name) => ({ name, folders: ['global/excel', 'global/excel/base'] })),
    ...['runes.json', 'gems.json'].flatMap((f) => ['큰 글씨', '작은 글씨'].map((d) => ({ name: `${d}/${f}`, folders: ['local/lng/strings'] }))),
    { name: 'panel.sprite', folders: ['hd/global/ui/panel'] },
    { name: 'icon.sprite', folders: ['hd/global/ui/items', 'hd/global/ui/spells', 'hd/global/ui/아주 긴 폴더 이름이 들어 있어도 창이 옆으로 넘치지 않는지 확인하는 예시/icons'] },
    ...['새 그림 1.sprite', '새 그림 2.sprite'].map((name) => ({ name, folders: [] })),
  ];
  return { ...candidate('파일만 든 스킨', ''), files: files.length, loose: files };
};

const at = (name: string) => {
  const i = skins.findIndex((s) => s.name === name);
  if (i < 0) throw new Error(`${name} 없음. 새로고침 필요`);
  return i;
};
const edit = (name: string, change: Partial<Skin>) => {
  skins = skins.with(at(name), { ...skins[at(name)]!, ...change });
};

/** 앱처럼 게임 폴더를 찾은 채로 시작한다. 찾지 못했을 때의 화면은 주소 뒤에 `?nogame` 을 붙여 본다 */
const found = { path: 'C:\\Program Files (x86)\\Diablo II Resurrected', version: '3.4.95032' };
let mod: Pick<ModStatus, 'game' | 'name' | 'canRestore'> = { game: location.search === '?nogame' ? null : found, name: 'modcube', canRestore: false };
let kept: Originals['kept'] = [];
const originals = (): Originals => ({ current: mod.game && '3.4.95032', missing: 0, kept, error: null });
let built = '';
let cancelled = false;
/** 모드를 만들면 충돌 해결을 저장한다. 스킨을 켜거나 꺼서 고른 것이 없어진 곳만 새 충돌이 된다 */
const solved = new Map<string, { text: string | null; hand: boolean }>();
const idOf = (file: string, { key, field, original, values }: Cells['cells'][number]) =>
  JSON.stringify([file, key, field, original, [...new Set(values.filter((v) => v !== null))].sort()]);
/** 같은 충돌이면 전에 한 대로, 후보가 달라졌으면 같은 곳에서 고른 것이 아직 있을 때만 그대로 */
const recall = <T>(from: Map<string, T>, id: string, place: string, offered: (old: T) => boolean): T | null => {
  const last = from.get(place);
  return from.get(id) ?? (last && offered(last) ? last : null);
};
const wordPlace = (file: string, c: Cells['cells'][number]) => JSON.stringify([file, c.key, c.field]);
const partPlace = (p: PartConflict) => JSON.stringify([p.file, p.item, p.field]);
const offers = (options: { id: string }[]) => (old: { id: string | null } | null) => old !== null && old.id !== 'both' && options.some((o) => o.id === old.id);
const chosen = () => mod.name + JSON.stringify(skins.filter((s) => s.enabled).map((s) => [s.name, [...(outOf.get(s.files) ?? [])]])) + JSON.stringify(custom);

/** 문구를 바꾸는 가짜 스킨. 이름과 순서는 화면에서 바뀌므로 파일 수로 알아본다 */
type Kind = 'color' | 'english' | 'short' | 'star' | 'effect' | 'old';
const WORDS = new Map<number, Kind>([[4, 'color'], [5, 'english'], [6, 'short'], [7, 'star'], [8, 'effect'], [9, 'old']]);

/** 스킨 셋이 충돌하는 곳, 새로 넣은 문구, 긴 글, 모르는 색이 모두 나온다 */
const words = (): { conflicts: Cells[]; settled: Cells[] } => {
  const on = skins.filter((s) => s.enabled && WORDS.has(s.files));
  const names = on.map((s) => s.name);
  type By = Partial<Record<Kind, string>>;
  const cell = (key: string, original: string | null, by: By, field = 'koKR') => ({ key, field, original, values: on.map((s) => by[WORDS.get(s.files)!] ?? null) });
  const potions: Record<string, By> = {
    '치유 물약': { star: '★ 치유 물약', effect: '치유 물약 (생명력을 천천히 채워 줍니다)', old: '빨간 물약' },
    '마나 물약': { star: '★ 마나 물약', effect: '마나 물약 (마나를 천천히 채워 줍니다)', old: '파란 물약' },
  };
  const plain: [string, string, string, string?][] = [
    ['치유 물약', 'Healing Potion', 'ÿc1', 'HP'], ['마나 물약', 'Mana Potion', 'ÿc3', 'MP'], ['해독 물약', 'Antidote', 'ÿc2', '해독'],
    ['귀환 두루마리', 'Scroll of Return', 'ÿc8', '귀환'], ['감정 두루마리', 'Scroll of Lore', 'ÿc8', '감정'], ['열쇠', 'Key', 'ÿc9'],
  ];
  const kinds = [['단검', 'Dagger'], ['장검', 'Long Sword'], ['도끼', 'Axe'], ['활', 'Bow'], ['지팡이', 'Staff'], ['투구', 'Helm'], ['갑옷', 'Armor'], ['장갑', 'Gloves'], ['장화', 'Boots'], ['방패', 'Shield']] as const;
  const looks = [['낡은', 'Old'], ['튼튼한', 'Sturdy'], ['빛나는', 'Shining'], ['날카로운', 'Sharp'], ['무거운', 'Heavy'], ['가벼운', 'Light'], ['검은', 'Black'], ['하얀', 'White'], ['붉은', 'Red'], ['푸른', 'Blue']] as const;
  const items = [
    ...plain.map(([ko, en, color, short]) => cell(en, ko, { color: color + ko, english: en, short, ...potions[ko] })),
    ...looks.flatMap(([ko, en]) => kinds.map(([k, e]) => cell(`${en} ${e}`, `${ko} ${k}`, { color: `ÿc2${ko} ${k}`, english: `${en} ${e}` }))),
  ];
  const ui = [
    cell('CharLevel', '레벨 %d', { color: 'ÿc2레벨 %d', english: 'Level %d', short: 'Lv %d' }),
    cell('RuneHelp', null, { color: '룬을 홈에 끼우면\n무기가 강해집니다. ÿcU(15~25)ÿc3 저항', english: 'Put runes in the sockets of a weapon to make it stronger. This text is long on purpose, to check that it does not stretch the table.' }),
    cell('Exit', 'Exit', { color: 'ÿc1Exit', short: 'Quit' }, 'enUS'),
  ];
  // 둘 이상이 다르게 바꾼 곳만 충돌이다
  const clash = (file: string, cells: Cells['cells']) => ({ file, skins: names, cells: cells.filter((c) => new Set(c.values.filter((v) => v !== null)).size > 1) });
  const conflicts = [clash('local/lng/strings/item-names.json', items), clash('local/lng/strings/ui.json', ui)].filter((f) => f.cells.length > 0);
  const settled = [{ file: 'local/lng/strings/item-names.json', skins: names, cells: Array.from({ length: 65_000 }, (_, n) => cell(`Gem ${n + 1}`, `보석 ${n + 1}`, { color: `ÿc2보석 ${n + 1}` })) }];
  return on.length > 1 ? { conflicts, settled } : { conflicts: [], settled: [] };
};

/** 이미지를 바꾸는 가짜 스킨. 파일 수로 알아본다 */
const PAINTS = new Map([[20, '#6b2fb5'], [21, '#b02a4a'], [22, '#3f6f5a'], [23, '#2f5fb0'], [24, '#2f8a3f']]);
const RUNES = 'el eld tir nef eth ith tal ral ort thul amn sol shael dol hel io lum ko fal lem pul um mal ist gul vex ohm lo sur ber jah cham zod'.split(' ');
const BUTTONS = ['amazon', 'assassin', 'barbarian', 'sorceress'];
const imageOf = new Map<string, ImageConflict['saved']>();
const imageId = (i: ImageConflict) => JSON.stringify([i.file, i.options.map((o) => o.id).sort()]);

/** 스킨 셋이 충돌하는 곳, 여러 장이 이어진 버튼, 읽지 못하는 이미지가 모두 나온다 */
const imageConflicts = (): ImageConflict[] => {
  const on = skins.filter((s) => s.enabled && PAINTS.has(s.files));
  const clash = (file: string, kinds: number[], bytes: number): ImageConflict[] => {
    const options = on.filter((s) => kinds.includes(s.files)).map((s) => ({ id: String(s.files), skins: [s.name], bytes }));
    if (options.length < 2) return [];
    const image: ImageConflict = { file, options, base: options.at(-1)!.id, saved: null };
    return [{ ...image, saved: recall(imageOf, imageId(image), image.file, offers(options)) }];
  };
  return [
    ...RUNES.flatMap((r, n) => clash(`hd/global/ui/items/misc/rune/${r}_rune.sprite`, n < 6 ? [20, 21, 22] : [20, 21], 48_100)),
    ...BUTTONS.flatMap((b) => clash(`hd/global/ui/panel/buttons/${b}.sprite`, [23, 24], 254_056)),
    ...clash('hd/global/ui/panel/buttons/unknown.sprite', [23, 24], 91_300),
  ];
};

const paint = (file: string, kind: number): Picture | null => {
  const name = file.slice(file.lastIndexOf('/') + 1).replace(/(_rune)?\.sprite$/, '');
  if (name === 'unknown') return null;
  const rune = RUNES.indexOf(name);
  const [size, frames] = rune < 0 ? [126, 4] : [98, 1];
  const canvas = document.createElement('canvas');
  canvas.width = size * frames;
  canvas.height = size;
  const c = canvas.getContext('2d')!;
  for (let n = 0; n < frames; n++) {
    c.setTransform(1, 0, 0, 1, n * size, 0);
    c.globalAlpha = 1 - n * 0.2;
    c.fillStyle = PAINTS.get(kind)!;
    c.beginPath();
    c.roundRect(8, 14, size - 16, size - 24, rune < 0 ? 4 : 18);
    c.fill();
    c.fillStyle = '#fff';
    c.textAlign = 'center';
    c.font = 'bold 22px sans-serif';
    c.fillText(rune < 0 ? name.slice(0, 8) : name, size / 2, size - 24);
    if (rune >= 0) {
      c.font = `bold ${kind === 22 ? 44 : 20}px sans-serif`;
      c.fillText(String(rune + 1), size / 2, 50);
    }
  }
  return { width: canvas.width, height: size, frames, pixels: c.getImageData(0, 0, canvas.width, size).data as Picture['pixels'] };
};

/** 배치와 모델을 바꾸는 가짜 스킨. 파일 수로 알아본다 */
const partOf = new Map<string, PartConflict['saved']>();
const partId = (p: PartConflict) => JSON.stringify([p.file, p.item, p.field, p.options.map((o) => o.value).sort()]);

/** 둘 다 넣을 수 있는 곳, 통째로 고르는 지형, 색, 스킨 셋이 충돌하는 곳이 모두 나온다 */
const partConflicts = (): PartConflict[] => {
  type Option = PartConflict['options'][number];
  const on = skins.filter((s) => s.enabled);
  const counts = new Map<string, number>();
  const clash = (file: string, item: string[], field: string | null, original: unknown, by: Record<number, { kind: Option['kind']; value?: unknown }>, both = false): PartConflict[] => {
    const text = (v: unknown) => (v === undefined ? null : JSON.stringify(v, null, 2));
    const options: Option[] = on.filter((s) => by[s.files]).map((s) => ({ id: String(s.files), kind: by[s.files]!.kind, skins: [s.name], value: text(by[s.files]!.value) }));
    if (options.length < 2) return [];
    const base = options.at(-1)!.id;
    if (both) options.push({ id: 'both', kind: 'both', skins: [], value: null });
    else if (options[0]!.kind !== 'file') options.unshift({ id: 'original', kind: 'original', skins: [], value: text(original) });
    const at = counts.get(file) ?? 0;
    counts.set(file, at + 1);
    const part: PartConflict = { file, at, item, field, options, base, saved: null };
    return [{ ...part, saved: recall(partOf, partId(part), partPlace(part), offers(options)) }];
  };
  const effect = (name: string, y: number) => ({ kind: 'value' as const, value: { type: 'Entity', name: 'vfx', components: [{ type: 'VfxDefinitionComponent', filename: `data/hd/vfx/${name}.particles` }, { type: 'TransformDefinitionComponent', position: { x: 0, y, z: 0 } }] } });
  const chests = ['chests/wood_chest', 'chests/large_chest', 'chests/jungle_chest', 'chests/tomb_chest', 'caskets/casket', 'caskets/tomb'];
  const button = 'global/ui/layouts/characterdifficultymodalhd.json';
  return [
    ...clash(button, ['Frame', 'Hell'], 'rect', { x: -236, y: 302, width: 408 }, { 32: { kind: 'value', value: { x: -236, y: 260, width: 408 } }, 33: { kind: 'value', value: { x: -200, y: 302 } }, 34: { kind: 'value', value: { x: -300, y: 302, width: 540, height: 120 } } }),
    ...clash(button, ['Frame', 'Hell'], 'textColor', { r: 1, g: 1, b: 1, a: 1 }, { 33: { kind: 'value', value: { r: 1, g: 0.3, b: 0.3, a: 1 } }, 34: { kind: 'value', value: { r: 0.95, g: 0.8, b: 0.4, a: 1 } } }),
    ...clash('hd/env/weather/vis_event_map.json', ['Desecrated'], 'inTransitionTime', 5, { 30: { kind: 'value', value: 0 }, 32: { kind: 'value', value: 2 } }),
    ...clash('hd/env/weather/vis_event_map.json', ['Desecrated'], 'outTransitionTime', 5, { 30: { kind: 'value', value: 0 }, 32: { kind: 'value', value: 2 } }),
    ...chests.flatMap((c) => Array.from({ length: 8 }, (_, n) => clash(`hd/objects/${c}_${n + 1}.json`, ['vfx'], null, undefined, { 30: effect('light_pillar', -1), 31: effect('sparkle', 0.5) }, true)).flat()),
    ...clash('hd/env/preset/act3/travincal/travn.json', [], null, undefined, { 32: { kind: 'file' }, 33: { kind: 'file' } }),
  ];
};

/** 직접 지정한 소리와 글꼴 */
let custom: Custom = { sounds: [], font: null };
const SAMPLES = ['맑은 종소리.flac', '커다란 북소리.flac', '아주 긴 이름을 가진 소리 파일이 창에서 어떻게 보이는지 확인하는 예시.flac'];
const FACES = [{ name: '한글이 모두 있는 글꼴.ttf', hangul: 'all' }, { name: '한글이 일부만 있는 글꼴.ttf', hangul: 'some' }, { name: '영어 글꼴.ttf', hangul: 'none' }] as const;
let [soundPick, fontPick] = [0, 0];
const assetOf = new Map<string, AssetConflict['saved']>();
const assetId = (a: AssetConflict) => JSON.stringify([a.file, a.options.map((o) => o.id).sort()]);

/** 스킨끼리, 스킨과 직접 지정한 것이, 셋이 모두 충돌하는 곳이 나온다 */
const assetConflicts = (): AssetConflict[] => {
  const on = skins.filter((s) => s.enabled);
  const clash = (file: string, rune: number | null, by: Record<number, string | undefined>, own: string | undefined): AssetConflict[] => {
    const options: AssetConflict['options'] = on.filter((s) => by[s.files]).map((s) => ({ id: by[s.files]!, skins: [s.name], custom: false }));
    if (own) options.push({ id: own, skins: [], custom: true });
    if (options.length < 2) return [];
    const asset: AssetConflict = { file, rune, options, base: options.at(-1)!.id, saved: null };
    return [{ ...asset, saved: recall(assetOf, assetId(asset), asset.file, offers(options)) }];
  };
  return [
    ...RUNES.flatMap((_, n) => clash(`rune${n + 1}`, n + 1, { 40: n < 20 ? '520' : '780', ...(n >= 14 && { 41: '260' }) }, soundOf(custom.sounds, n + 1)?.id)),
    ...['kodia', 'irisl', 'blizzardglobaltcunicode'].flatMap((f) => clash(f, null, f === 'kodia' ? { 40: 'skin' } : {}, custom.font?.targets.includes(f) ? custom.font.id : undefined)),
  ];
};

/** `id` 를 음 높이로 쓰는 짧은 소리 (wav) */
const beep = (id: string): Blob => {
  const [rate, pitch] = [22_050, (Number(id.replace(/\D/g, '')) || 440) * 2];
  const samples = Int16Array.from({ length: rate * 0.6 }, (_, n) => Math.sin((n / rate) * pitch * 2 * Math.PI) * 28_000 * Math.exp((-n / rate) * 4));
  const head = new DataView(new ArrayBuffer(44));
  const text = (at: number, t: string) => [...t].forEach((c, n) => head.setUint8(at + n, c.charCodeAt(0)));
  text(0, 'RIFF');
  head.setUint32(4, 36 + samples.byteLength, true);
  text(8, 'WAVEfmt ');
  head.setUint32(16, 16, true);
  head.setUint16(20, 1, true);
  head.setUint16(22, 1, true);
  head.setUint32(24, rate, true);
  head.setUint32(28, rate * 2, true);
  head.setUint16(32, 2, true);
  head.setUint16(34, 16, true);
  text(36, 'data');
  head.setUint32(40, samples.byteLength, true);
  return new Blob([head, samples], { type: 'audio/wav' });
};
/** 글꼴 파일을 저장소에 넣지 않으려고 컴퓨터에 있는 것을 쓴다 */
const face = (id: string) => (id === 'skin' ? 'local("AppleMyungjo"), local("Batang")' : 'local("Apple SD Gothic Neo Bold"), local("AppleSDGothicNeo-Bold"), local("Malgun Gothic Bold")');

/** 스킨에서 뺀 것. 이름은 화면에서 바뀌므로 파일 수로 기억한다 */
const outOf = new Map<number, Set<string>>();

/** 그림, 소리, 문구, 파일 이름만 보이는 것, 게임에 없던 것, 줄이 아주 많은 것이 모두 나온다 */
const contents = (s: Skin): Contents => {
  const part = (kind: Part['kind'], id: string, name: string, more: Partial<Part> = {}): Part => ({ id, name, kind, word: null, added: false, out: outOf.get(s.files)?.has(id) ?? false, ...more });
  const files = (folder: string, names: string[], count: number, added = false) => names.flatMap((n) => Array.from({ length: count }, (_, i) => part('file', `${folder}/${n}_${i + 1}`, `${n}_${i + 1}`, { added })));
  const runes = RUNES.map((r, n) => part('image', `hd/global/ui/items/misc/rune/${r}_rune.sprite`, runeName(n + 1)));
  const needsOriginal = !kept.some((k) => k.version === '3.4.95032');
  if (PAINTS.has(s.files) && s.files < 23) return { groups: [{ name: '룬 아이콘', parts: runes }], needsOriginal: false };
  if (s.files !== 523) return { groups: s.files ? [{ name: '그 밖의 파일', parts: files('hd/etc', ['file'], s.files) }] : [], needsOriginal: false };
  const word = (key: string, original: string | null, text: string) => part('word', `word/${key}`, key, { word: { original, text }, added: original === null });
  const words = needsOriginal
    ? [part('file', 'local/lng/strings/item-names.json', 'item-names'), part('file', 'local/lng/strings/ui.json', 'ui')]
    : [
        word('hp1', '치유 물약', 'ÿc1HP'), word('mp1', '마나 물약', 'ÿc3MP'), word('tsc', '귀환 두루마리', 'ÿc8귀환'), word('RuneHelp', null, '룬을 홈에 끼우면\n무기가 강해집니다'),
        ...RUNES.map((r, n) => word(r, `${runeName(n + 1).split(' ')[1]} 룬`, `ÿc8★ ${runeName(n + 1)} 룬`)),
        ...Array.from({ length: 3000 }, (_, n) => word(`gem${n + 1}`, `보석 ${n + 1}`, `ÿc2보석 ${n + 1}`)),
      ];
  return {
    needsOriginal,
    groups: [
      { name: '룬 아이콘', parts: runes },
      { name: '룬 소리', parts: RUNES.map((_, n) => part('sound', `rune${n + 1}`, runeName(n + 1))) },
      { name: '화면 이미지', parts: [...BUTTONS, 'unknown'].map((b) => part('image', `hd/global/ui/panel/buttons/${b}.sprite`, b)) },
      { name: '문구', parts: words },
      { name: '화면 배치', parts: files('global/ui/layouts', ['characterpanelhd', 'hudpanelhd'], 1) },
      { name: '상자', parts: files('hd/objects/chests', ['wood_chest', 'large_chest', 'jungle_chest'], 8) },
      { name: '1막 나무', parts: files('hd/env/foliage/act1', ['act1_trees_elm', 'act1_trees_maple'], 12) },
      { name: '이펙트', parts: files('hd/vfx/particles', ['light_pillar'], 6, true) },
      { name: 'hd/roomtiles', parts: files('hd/roomtiles', ['act_1_cave_down'], 5) },
    ],
  };
};

const imports = new Map<number, Candidate[]>();
let nextId = 1;

let updateChecks = 0;

export const demoBackend: Backend = {
  async list() {
    const on = skins.filter((s) => s.enabled && WORDS.has(s.files));
    const images = imageConflicts();
    const parts = partConflicts();
    const shared = (a: string, b: string) => images.filter((i) => [a, b].every((s) => i.options.some((o) => o.skins.includes(s)))).length
      + new Set(parts.filter((p) => [a, b].every((s) => p.options.some((o) => o.skins.includes(s)))).map((p) => p.file)).size;
    return skins.map((s) => ({
      ...s,
      trimmed: (outOf.get(s.files)?.size ?? 0) > 0,
      overlaps: skins.filter((o) => o !== s).map((o) => ({ name: o.name, files: on.includes(s) && on.includes(o) ? 2 : shared(s.name, o.name) })).filter((o) => o.files > 0),
    }));
  },
  enable: async (names, enabled) => names.forEach((n) => edit(n, { enabled })),
  async move(names, to) {
    skins = moved(skins, (s) => names.includes(s.name), to);
  },
  async rename(name, newName) {
    if (!newName.trim()) throw '이름 없음';
    if (name !== newName && skins.some((s) => s.name === newName)) throw `이미 있는 이름: ${newName}`;
    edit(name, { name: newName });
  },
  describe: async (name, description) => edit(name, { description }),
  picture: async () =>
    new Blob(['<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360"><rect width="640" height="360" fill="#b8802c"/></svg>'], {
      type: 'image/svg+xml',
    }),
  setPicture: async (name) => edit(name, { hasImage: true }),
  async remove(names) {
    skins = skins.filter((s) => !names.includes(s.name));
  },
  openFolder: async () => {},
  contents: async (name) => contents(skins[at(name)]!),
  async exclude(name, parts, out) {
    const { files } = skins[at(name)]!;
    const all = new Set(outOf.get(files));
    for (const p of parts) out ? all.add(p) : all.delete(p);
    outOf.set(files, all);
  },
  partImage: async (name, part) => paint(part, PAINTS.has(skins[at(name)]!.files) ? skins[at(name)]!.files : 20),
  partSound: async (_, part) => beep(String(220 + (Number(part.replace(/\D/g, '')) || 1) * 20)),
  async inspect(path) {
    if (path.endsWith('.rar')) throw 'rar, 7z 미지원. 압축 풀고 폴더로 추가';
    const flat = path.includes('파일만');
    if (flat && !kept.some((k) => k.version === '3.4.95032')) return { id: nextId++, source: path, candidates: [], skipped: [], stray: 0, needsGame: true };
    const candidates = flat ? [loose()] : path.includes('여러')
      ? [candidate('1번 버전', '1번 버전/data'), candidate('2번 버전', '2번 버전/data'), candidate('영어 이름으로 바꾸기', '영어 이름으로 바꾸기/data')]
      : [candidate('영어 이름으로 바꾸기', 'data')];
    const id = nextId++;
    imports.set(id, candidates);
    const skipped = path.endsWith('.mpq')
      ? [
          { name: 'data/hd/global/sfx/rune.flac', reason: '압축 오류', files: 1 },
          { name: '파일 3개', reason: '이름 확인 불가', files: 3 },
        ]
      : [];
    return { id, source: path, candidates, skipped, stray: path.includes('여러') ? 2 : 0, needsGame: false };
  },
  async commit(id, choices) {
    for (const c of choices) {
      if (!c.replace) skins = [...skins, skin(c.name, true, '', c.places.length > 0 ? c.places.filter((p) => p !== null).length : imports.get(id)![c.index]!.files)];
    }
    imports.delete(id);
    return choices.map((c) => c.name);
  },
  cancel: async (id) => void imports.delete(id),
  modStatus: async () => ({ ...mod, state: !mod.game || !built ? 'none' : built === chosen() ? 'current' : 'stale', risky: [], custom }),
  async chooseGame(path) {
    mod = { ...mod, game: { path, version: '3.4.95032' } };
  },
  async nameMod(name) {
    if (!/^[a-z0-9][\w-]*$/i.test(name)) throw '영문, 숫자, -, _ 만 가능';
    mod = { ...mod, name };
  },
  settled: async () => words().settled,
  image: async (file, name) => paint(file, skins[at(name)]!.files),
  async build(_, picks, onProgress) {
    cancelled = false;
    const { conflicts } = words();
    const images = imageConflicts();
    const parts = partConflicts();
    const assets = assetConflicts();
    if (!picks && conflicts.length + images.length + parts.length + assets.length > 0) {
      const saved: Review['saved'] = {};
      for (const { file, cells } of conflicts) {
        saved[file] = {};
        cells.forEach((c, n) => {
          const old = recall(solved, idOf(file, c), wordPlace(file, c), (o) => o.text !== null && [c.original, ...c.values].includes(o.text));
          if (old) saved[file]![n] = old;
        });
      }
      return { conflicts: { fingerprint: chosen(), files: conflicts, saved, images, parts, assets } };
    }
    for (let done = 0; done <= 551; done += 19) {
      onProgress(done, 551);
      await new Promise((r) => setTimeout(r, 60));
      if (cancelled) throw '중단됨. 기존 모드 유지';
    }
    const none = { id: null, hand: false };
    for (const { file, cells } of conflicts) cells.forEach((c, n) => [idOf(file, c), wordPlace(file, c)].forEach((k) => solved.set(k, picks?.files[file]?.[n] ?? { text: null, hand: false })));
    for (const i of images) [imageId(i), i.file].forEach((k) => imageOf.set(k, picks?.images[i.file] ?? none));
    for (const p of parts) [partId(p), partPlace(p)].forEach((k) => partOf.set(k, picks?.parts[p.file]?.[p.at] ?? none));
    for (const a of assets) [assetId(a), a.file].forEach((k) => assetOf.set(k, picks?.assets[a.file] ?? none));
    mod = { ...mod, canRestore: built !== '' };
    const newName = built === '';
    built = chosen();
    const count = conflicts.reduce((n, f) => n + f.cells.length, parts.length);
    return { built: { skins: 3, files: 551, overlapped: 0, merged: 3, conflicts: count, images: images.length, assets: assets.length, unmerged: [], millis: 640, newName, keptAs: null } };
  },
  async cancelBuild() {
    cancelled = true;
  },
  async prepareOriginals() {
    await new Promise((r) => setTimeout(r, 800));
    if (mod.game && !kept.some((k) => k.version === '3.4.95032')) kept = [{ version: '3.4.95032', bytes: 77_400_000 }, ...kept];
    return originals();
  },
  async deleteOriginal(version) {
    kept = kept.filter((k) => k.version !== version);
    return originals();
  },
  async addSound(path, from, to) {
    custom = { ...custom, sounds: [...custom.sounds, { id: `own-${300 + nextId++ * 110}`, name: path, from, to }] };
  },
  async placeSound(id, from, to) {
    custom = { ...custom, sounds: custom.sounds.map((s) => (s.id === id ? { ...s, from, to } : s)) };
  },
  async removeSound(id) {
    custom = { ...custom, sounds: custom.sounds.filter((s) => s.id !== id) };
  },
  customSound: async (id) => beep(id),
  async setFont(path) {
    const got = FACES.find((f) => f.name === path);
    custom = { ...custom, font: got ? { id: `own-${got.name}`, ...got, targets: custom.font?.targets ?? ['kodia'] } : null };
  },
  async setFontTargets(targets) {
    if (custom.font) custom = { ...custom, font: { ...custom.font, targets } };
  },
  customFont: async () => face('own'),
  assetSound: async (_, id) => beep(id),
  assetFont: async (_, id) => face(id),
  copy: (text) => navigator.clipboard.writeText(text),
  ready: async () => '1.0.0',
  // 처음에는 없음, 직접 누르면 실패, 새 버전 순서로
  async checkUpdate() {
    await new Promise((r) => setTimeout(r, 500));
    // 개발 화면은 켤 때 두 번 검사한다 (StrictMode)
    const n = ++updateChecks;
    if (n === 3) throw '연결 실패';
    return n > 3 ? '1.1.0' : null;
  },
  async installUpdate(onProgress) {
    for (let done = 0; done <= 50; done++) {
      onProgress(done * 100_000, 5_000_000);
      await new Promise((r) => setTimeout(r, 60));
    }
    location.reload();
  },
  restoreMod: async () => void (built = '이전'),
  pick: async (what) => (what === 'sound' ? [SAMPLES[soundPick++ % SAMPLES.length]!] : what === 'font' ? [FACES[fontPick++ % FACES.length]!.name] : what === 'game' ? ['C:\\Program Files (x86)\\Diablo II Resurrected'] : what === 'archive' ? ['스킨 하나.mpq', '파일만 든 스킨.zip', '깨진 파일.rar'] : what === 'folder' ? ['여러 버전'] : ['그림.png']),
  onDrop: () => () => {},
};
