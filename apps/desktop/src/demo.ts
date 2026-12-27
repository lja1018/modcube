import type { Backend, Candidate, Cells, ModStatus, Originals, Skin } from './backend.ts';

/** 브라우저에서 화면만 볼 때 쓰는 가짜 보관함. 개발 서버에서만 불러온다 */
const skin = (name: string, enabled: boolean, description: string, files: number, hasImage = false): Skin => ({
  name, enabled, description, files, hasImage, overlaps: [],
});

let skins: Skin[] = [
  skin('빛기둥 예시', true, '떨어진 아이템에 빛기둥을 세웁니다', 12, true),
  skin('문자열 예시', true, '아이템 이름에 색을 넣습니다', 4),
  skin('아주 긴 이름을 가진 스킨이 표에서 어떻게 보이는지 확인하는 예시 (부적, 보석, 키, 룬)', false, '설명도 아주 길어서 한 줄에 다 들어가지 않는 경우를 확인합니다. 줄임표로 잘리고 마우스를 올리면 전체가 보여야 합니다', 625),
  skin('번역 예시', true, '', 4),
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
  if (i < 0) throw new Error(`${name} 스킨을 찾을 수 없습니다`);
  return i;
};
const edit = (name: string, change: Partial<Skin>) => {
  skins = skins.with(at(name), { ...skins[at(name)]!, ...change });
};

let mod: Pick<ModStatus, 'game' | 'name' | 'canRestore'> = { game: null, name: 'modcube', canRestore: false };
let kept: Originals['kept'] = [];
const originals = (): Originals => ({ current: mod.game && '3.4.95032', missing: 0, kept, error: null });
let built = '';
let cancelled = false;
const chosen = () => mod.name + JSON.stringify(skins.filter((s) => s.enabled).map((s) => s.name));

/** 스킨 셋이 부딪히는 곳, 새로 넣은 문구, 긴 글, 모르는 색이 모두 나온다 */
const words = (): { conflicts: Cells[]; settled: Cells[] } => {
  const on = skins.filter((s) => s.enabled && s.files === 4).map((s) => s.name);
  const names = ['빛기둥 예시', ...on];
  const cell = (key: string, original: string | null, values: (string | null)[], field = 'koKR') => ({ key, field, original, values });
  const many = Array.from({ length: 440 }, (_, n) => cell(`Unique ${n + 1}`, `검은 혀 ${n + 1}`, [n % 9 === 0 ? `ÿc1검은 혀 ${n + 1}` : null, `ÿc4검은 혀 ${n + 1}`, `ÿc4블랙텅 ${n + 1}`]));
  const conflicts = [
    { file: 'local/lng/strings/item-names.json', skins: names, cells: many },
    {
      file: 'local/lng/strings/ui.json', skins: names,
      cells: [
        cell('StrChatLevel', '레벨 %d', [null, 'ÿc2레벨 %d', '%d 레벨']),
        cell('NewHelp', null, [null, '첫 줄\n둘째 줄 ÿcU(15~25)ÿc3 저항', '아주 긴 글이 들어 있어도 표가 옆으로 넘치지 않고 아래에서 전체를 볼 수 있는지 확인하는 예시입니다']),
        cell('Exit', 'Exit', ['Quit', 'Leave', null], 'enUS'),
      ],
    },
  ];
  const settled = [{ file: 'local/lng/strings/item-names.json', skins: names, cells: Array.from({ length: 65_000 }, (_, n) => cell(`Item ${n + 1}`, `물건 ${n + 1}`, [null, `ÿc2물건 ${n + 1}`, null])) }];
  return on.length > 1 ? { conflicts, settled } : { conflicts: [], settled: [] };
};

const imports = new Map<number, Candidate[]>();
let nextId = 1;

export const demoBackend: Backend = {
  async list() {
    const on = skins.filter((s) => s.enabled && s.files === 4);
    return skins.map((s) => ({
      ...s,
      overlaps: on.includes(s) ? on.filter((o) => o !== s).map((o) => ({ name: o.name, files: 4 })) : [],
    }));
  },
  enable: async (name, enabled) => edit(name, { enabled }),
  async move(name, to) {
    const i = at(name);
    skins = skins.toSpliced(i, 1).toSpliced(to, 0, skins[i]!);
  },
  async rename(name, newName) {
    if (!newName.trim()) throw '이름을 입력해 주세요';
    if (name !== newName && skins.some((s) => s.name === newName)) throw `${newName} 스킨이 이미 있습니다`;
    edit(name, { name: newName });
  },
  describe: async (name, description) => edit(name, { description }),
  picture: async () =>
    new Blob(['<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360"><rect width="640" height="360" fill="#b8802c"/></svg>'], {
      type: 'image/svg+xml',
    }),
  setPicture: async (name) => edit(name, { hasImage: true }),
  async remove(name) {
    skins = skins.toSpliced(at(name), 1);
  },
  openFolder: async () => {},
  async inspect(path) {
    if (path.endsWith('.rar')) throw 'rar·7z 는 불러올 수 없습니다';
    const flat = path.includes('파일만');
    if (flat && !kept.some((k) => k.version === '3.4.95032')) return { id: nextId++, source: path, candidates: [], skipped: [], stray: 0, needsGame: true };
    const candidates = flat ? [loose()] : path.includes('여러')
      ? [candidate('1번 버전', '1번 버전/data'), candidate('2번 버전', '2번 버전/data'), candidate('번역 예시', '번역 예시/data')]
      : [candidate('번역 예시', 'data')];
    const id = nextId++;
    imports.set(id, candidates);
    const skipped = path.endsWith('.mpq')
      ? [
          { name: 'data/hd/global/sfx/rune.flac', reason: '압축을 풀지 못함', files: 1 },
          { name: '이름을 알 수 없는 파일 3개', reason: '이름 목록이 들어 있지 않고, 게임 파일 이름과도 맞지 않음', files: 3 },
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
  modStatus: async () => ({ ...mod, state: !mod.game || !built ? 'none' : built === chosen() ? 'current' : 'stale', risky: [] }),
  async chooseGame(path) {
    mod = { ...mod, game: { path, version: '3.4.95032' } };
  },
  async nameMod(name) {
    if (!/^[a-z0-9][\w-]*$/i.test(name)) throw '모드 이름에는 영문, 숫자, -, _ 만 쓸 수 있습니다';
    mod = { ...mod, name };
  },
  settled: async () => words().settled,
  async build(_, picks, onProgress) {
    cancelled = false;
    const { conflicts } = words();
    if (!picks && conflicts.length > 0) return { conflicts: { fingerprint: chosen(), files: conflicts } };
    for (let done = 0; done <= 551; done += 19) {
      onProgress(done, 551);
      await new Promise((r) => setTimeout(r, 60));
      if (cancelled) throw '모드 만들기를 취소했습니다. 쓰던 모드는 그대로입니다';
    }
    mod = { ...mod, canRestore: built !== '' };
    const newName = built === '';
    built = chosen();
    const count = conflicts.reduce((n, f) => n + f.cells.length, 0);
    return { built: { skins: 3, files: 551, overlapped: 71, merged: 3, conflicts: count, unmerged: [], millis: 640, newName, keptAs: null } };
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
  copy: (text) => navigator.clipboard.writeText(text),
  restoreMod: async () => void (built = '이전'),
  pick: async (what) => (what === 'game' ? ['C:\\Program Files (x86)\\Diablo II Resurrected'] : what === 'archive' ? ['스킨 하나.mpq', '파일만 든 스킨.zip', '깨진 것.rar'] : what === 'folder' ? ['여러 버전'] : ['그림.png']),
  onDrop: () => () => {},
};
