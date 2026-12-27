import type { FontData } from './preview.tsx';

/** 화면이 쓰는 파일 처리. 앱에서는 Tauri(`tauri.ts`), 브라우저 개발에서는 가짜 자료(`demo.ts`)가 들어온다 */
export interface Backend {
  list(): Promise<Skin[]>;
  enable(names: string[], enabled: boolean): Promise<void>;
  /** 목록 순서대로 한데 모아 옮긴다. `to` 는 나머지 중 몇 개가 그 위에 오는지 (0 이 맨 위) */
  move(names: string[], to: number): Promise<void>;
  rename(name: string, newName: string): Promise<void>;
  describe(name: string, description: string): Promise<void>;
  picture(name: string): Promise<Blob>;
  setPicture(name: string, path: string): Promise<void>;
  remove(names: string[]): Promise<void>;
  openFolder(name: string): Promise<void>;
  /** 스킨이 바꾸는 것 */
  contents(name: string): Promise<Contents>;
  /** `Part.id` 들을 빼거나(`out`) 다시 넣는다. 스킨 파일은 그대로 둔다 */
  exclude(name: string, parts: string[], out: boolean): Promise<void>;
  /** 읽지 못하는 그림이면 null */
  partImage(name: string, part: string): Promise<Picture | null>;
  partSound(name: string, part: string): Promise<Blob>;
  inspect(path: string): Promise<Inspection>;
  commit(id: number, choices: Choice[]): Promise<string[]>;
  cancel(id: number): Promise<void>;
  modStatus(): Promise<ModStatus>;
  chooseGame(path: string): Promise<void>;
  nameMod(name: string): Promise<void>;
  /** 충돌이 있는데 `picks` 가 null 이면 만들지 않고 충돌 목록을 돌려준다. `replaceForeign` 은 다른 곳에서 만든 같은 이름의 모드를 옮겨 두고 만들지 */
  build(replaceForeign: boolean, picks: Picks | null, onProgress: (done: number, total: number) => void): Promise<{ built: Built } | { conflicts: Review }>;
  /** 충돌 없이 합쳐지는 글자 */
  settled(): Promise<Cells[]>;
  /** 충돌한 이미지를 이 스킨의 것으로. 읽지 못하는 이미지면 null */
  image(file: string, skin: string): Promise<Picture | null>;
  cancelBuild(): Promise<void>;
  restoreMod(): Promise<void>;
  /** 지금 게임 버전의 비교용 원본이 없으면 만든다. 다른 일과 같이 해도 된다 */
  prepareOriginals(): Promise<Originals>;
  deleteOriginal(version: string): Promise<Originals>;
  /** 룬 드랍 소리를 직접 지정한다. 파일은 복사해 두고, `from` 번부터 `to` 번까지의 룬에 쓴다 */
  addSound(path: string, from: number, to: number): Promise<void>;
  placeSound(id: string, from: number, to: number): Promise<void>;
  removeSound(id: string): Promise<void>;
  customSound(id: string): Promise<Blob>;
  /** 게임 글꼴을 직접 지정한다. null 이면 뺀다 */
  setFont(path: string | null): Promise<void>;
  setFontTargets(targets: string[]): Promise<void>;
  customFont(): Promise<FontData>;
  /** 충돌한 소리와 글꼴. `AssetConflict.file` 과 `options` 의 `id` 로 찾는다 */
  assetSound(file: string, id: string): Promise<Blob>;
  assetFont(file: string, id: string): Promise<FontData>;
  copy(text: string): Promise<void>;
  /** 화면이 뜬 것을 알리고 앱 버전을 받는다 */
  ready(): Promise<string>;
  /** 새 버전이 있으면 그 버전, 없으면 null */
  checkUpdate(): Promise<string | null>;
  /** 찾은 새 버전을 받아 바꾸고 앱을 다시 켠다. `total` 은 모르면 0 */
  installUpdate(onProgress: (done: number, total: number) => void): Promise<void>;
  /** 고르지 않고 닫으면 빈 목록 */
  pick(what: 'archive' | 'folder' | 'picture' | 'game' | 'sound' | 'font'): Promise<string[]>;
  /** 창에 끌어다 놓은 파일. 돌려준 함수를 부르면 그만 듣는다 */
  onDrop(on: { hover(over: boolean): void; drop(paths: string[]): void }): () => void;
}

export interface Skin {
  name: string;
  enabled: boolean;
  description: string;
  hasImage: boolean;
  files: number;
  overlaps: { name: string; files: number }[];
  /** 일부를 빼고 쓰는지 */
  trimmed: boolean;
}

export interface Contents {
  groups: Group[];
  /** 비교용 게임 원본이 없어 문구를 하나씩 나누지 못했다. 이때 문구는 파일째로 들어 있다 */
  needsOriginal: boolean;
}

/** 스킨이 바꾸는 것 한 종류. 룬 소리, 문구, 1막 나무처럼 */
export interface Group {
  name: string;
  parts: Part[];
}

/** 하나씩 뺄 수 있는 것 */
export interface Part {
  id: string;
  name: string;
  kind: 'image' | 'sound' | 'word' | 'file';
  /** 문구일 때만. `original` 이 null 이면 스킨이 새로 넣은 문구다 */
  word: { original: string | null; text: string } | null;
  /** 게임에 원래 없던 것. 빼면 이 스킨의 다른 부분이 찾지 못할 수 있다 */
  added: boolean;
  out: boolean;
}

export interface Candidate {
  location: string;
  name: string;
  description: string;
  files: number;
  exists: boolean;
  /** 폴더 구조가 없어 자리를 정해야 하는 파일들. 폴더 구조가 있는 스킨은 비어 있다 */
  loose: Loose[];
}

export interface Loose {
  /** 받은 파일 안에서의 위치 */
  name: string;
  /** 들어갈 수 있는 게임 폴더. 하나면 그 자리가 맞고, 비었으면 게임에 없는 이름이다 */
  folders: string[];
}

export interface Inspection {
  id: number;
  source: string;
  candidates: Candidate[];
  /** mpq 에서 꺼내지 못해 빠지는 파일. 이름을 모르는 파일은 한 줄에 모으고 `files` 에 개수를 적는다 */
  skipped: { name: string; reason: string; files: number }[];
  /** 폴더 구조가 있는 스킨에 섞여 있어 넣지 않는 파일 수 */
  stray: number;
  /** 게임 파일 목록이 있어야 살펴볼 수 있다. 원본을 준비한 뒤 `inspect` 를 다시 부른다 */
  needsGame: boolean;
}

export interface ModStatus {
  game: { path: string; version: string | null } | null;
  name: string;
  /** 없음 / 지금 스킨 그대로 / 만든 뒤 스킨이 바뀜 / 다른 곳에서 만든 모드 */
  state: 'none' | 'current' | 'stale' | 'foreign';
  canRestore: boolean;
  /** 캐릭터에 영향을 줄 수 있는 켜진 스킨 */
  risky: string[];
  custom: Custom;
}

/** 스킨과 상관없이 직접 지정한 것 */
export interface Custom {
  /** 범위가 겹치면 뒤의 것을 쓴다 */
  sounds: CustomSound[];
  /** `targets` 는 바꿀 게임 글꼴 이름, `hangul` 은 한글이 모두 / 일부만 / 하나도 안 들어 있는지 */
  font: { id: string; name: string; targets: string[]; hangul: 'all' | 'some' | 'none' } | null;
}

export interface CustomSound {
  id: string;
  /** 고른 파일 이름 */
  name: string;
  from: number;
  to: number;
}

export interface Originals {
  /** 지금 설치된 게임의 버전 */
  current: string | null;
  /** 지금 버전에서 읽지 못해 빠진 파일 수 */
  missing: number;
  /** 새 버전부터 */
  kept: { version: string; bytes: number }[];
  /** 지금 버전을 준비하지 못한 이유 */
  error: string | null;
}

export interface Built {
  skins: number;
  files: number;
  /** 여러 스킨에 있어 아래쪽 스킨의 것을 통째로 쓴 파일 */
  overlapped: number;
  /** 여러 스킨이 바꾼 곳을 합친 파일 */
  merged: number;
  /** 여러 스킨이 같은 곳을 다르게 바꿔 하나를 골라 넣은 곳 */
  conflicts: number;
  /** 여러 스킨이 다르게 바꿔 하나를 골라 넣은 이미지 */
  images: number;
  /** 여러 개 중에 하나를 골라 넣은 룬 소리와 글꼴 */
  assets: number;
  /** 합치지 못한 파일. 이유가 같은 것끼리 모여 있다 */
  unmerged: { reason: string; files: string[] }[];
  millis: number;
  /** 실행 옵션을 새로 넣어야 한다 */
  newName: boolean;
  /** 다른 곳에서 만든 모드를 옮겨 둔 폴더 이름 */
  keptAs: string | null;
}

/** 만들기 전에 고를 충돌 */
export interface Review {
  /** `Picks` 에 그대로 돌려준다 */
  fingerprint: string;
  files: Cells[];
  /** 전에 해결한 충돌. `Cells.file` → 몇 번째 충돌인지. 없는 것은 새 충돌이다. 그냥 둔 곳은 `text` 가 null */
  saved: Record<string, Record<number, { text: string | null; hand: boolean }>>;
  images: ImageConflict[];
  parts: PartConflict[];
  assets: AssetConflict[];
}

/** 룬 하나의 소리나 게임 글꼴 하나를 바꾸는 것이 여러 개인 곳 */
export interface AssetConflict {
  /** 이 충돌의 이름. 글꼴이면 게임 글꼴 이름이다 */
  file: string;
  /** 몇 번 룬의 소리인지. 글꼴이면 null */
  rune: number | null;
  /** 목록 순서대로 스킨들의 것, 직접 지정한 것의 순서. 내용이 같으면 하나로 묶는다 */
  options: { id: string; skins: string[]; custom: boolean }[];
  /** 고르지 않으면 들어가는 것. 직접 지정한 것이고, 없으면 가장 아래쪽 스킨의 것이다 */
  base: string;
  /** 전에 해결한 방법. 새 충돌이면 null 이고, 그냥 둔 곳은 `id` 가 null */
  saved: { id: string | null; hand: boolean } | null;
}

/** 레이아웃이나 `hd` 의 JSON 에서 여러 스킨이 다르게 바꾼 곳 하나 */
export interface PartConflict {
  /** `data` 아래의 상대 경로 */
  file: string;
  /** 파일 안에서 몇 번째 충돌인지 */
  at: number;
  /** 바깥쪽부터 이 항목까지의 이름 */
  item: string[];
  /** 항목의 어느 값인지. 항목 전체면 null */
  field: string | null;
  /**
   * 게임 원본, 목록 순서대로 스킨들의 것, 모두 넣기의 순서. 내용이 같은 스킨은 하나로 묶는다.
   * 지형 파일은 섞지 않아 `file` 만 있다. 고른 스킨의 파일을 통째로 쓴다.
   * `value` 는 JSON 글이고, `edits` 면 바꾼 값만 모은 것이다. `original` 의 `value` 가 null 이면 항목을 원본 그대로 둔다
   */
  options: { id: string; kind: 'original' | 'value' | 'edits' | 'gone' | 'both' | 'file'; skins: string[]; value: string | null }[];
  /** 고르지 않으면 들어가는 것. 가장 아래쪽 스킨의 것이다 */
  base: string;
  /** 전에 해결한 방법. 새 충돌이면 null 이고, 그냥 둔 곳은 `id` 가 null */
  saved: { id: string | null; hand: boolean } | null;
}

/** 여러 스킨이 다르게 바꾼 이미지 하나. 고해상도와 저해상도 파일은 하나로 묶는다 */
export interface ImageConflict {
  /** `data` 아래의 상대 경로 */
  file: string;
  /** 목록 순서대로. 내용이 같은 스킨은 하나로 묶는다. `bytes` 는 파일 크기의 합 */
  options: { id: string; skins: string[]; bytes: number }[];
  /** 고르지 않으면 들어가는 것. 가장 아래쪽 스킨의 것이다 */
  base: string;
  /** 전에 해결한 방법. 새 충돌이면 null 이고, 그냥 둔 곳은 `id` 가 null */
  saved: { id: string | null; hand: boolean } | null;
}

/** 버튼 이미지는 눌렸을 때 같은 여러 장이 옆으로 이어져 있다 */
export interface Picture {
  width: number;
  height: number;
  /** 옆으로 이어진 장수 */
  frames: number;
  /** RGBA */
  pixels: Uint8ClampedArray<ArrayBuffer>;
}

/** 파일 하나에서 스킨들이 바꾼 곳 */
export interface Cells {
  file: string;
  /** 이 파일이 있는 스킨. 목록 순서대로 */
  skins: string[];
  /** `field` 는 언어. `values` 는 `skins` 와 같은 순서이고 바꾸지 않은 스킨은 null */
  cells: { key: string; field: string; original: string | null; values: (string | null)[] }[];
}

export interface Picks {
  fingerprint: string;
  /** `Cells.file` → `Cells.cells` 의 몇 번째 → 넣을 글자. `hand` 는 하나씩 직접 고르거나 쓴 것 */
  files: Record<string, Record<number, { text: string; hand: boolean }>>;
  /** `ImageConflict.file` → 고른 `options` 의 `id` */
  images: Record<string, { id: string; hand: boolean }>;
  /** `PartConflict.file` → `PartConflict.at` → 고른 `options` 의 `id` */
  parts: Record<string, Record<number, { id: string; hand: boolean }>>;
  /** `AssetConflict.file` → 고른 `options` 의 `id` */
  assets: Record<string, { id: string; hand: boolean }>;
}

export interface Choice {
  index: number;
  name: string;
  replace: boolean;
  /** `Candidate.loose` 와 같은 순서로 넣을 폴더. 빼는 파일은 null */
  places: (string | null)[];
}
