/** 화면이 쓰는 파일 처리. 앱에서는 Tauri(`tauri.ts`), 브라우저 개발에서는 가짜 자료(`demo.ts`)가 들어온다 */
export interface Backend {
  list(): Promise<Skin[]>;
  enable(name: string, enabled: boolean): Promise<void>;
  /** `to` 는 옮긴 뒤의 자리 (0 이 맨 위) */
  move(name: string, to: number): Promise<void>;
  rename(name: string, newName: string): Promise<void>;
  describe(name: string, description: string): Promise<void>;
  picture(name: string): Promise<Blob>;
  setPicture(name: string, path: string): Promise<void>;
  remove(name: string): Promise<void>;
  openFolder(name: string): Promise<void>;
  inspect(path: string): Promise<Inspection>;
  commit(id: number, choices: Choice[]): Promise<string[]>;
  cancel(id: number): Promise<void>;
  modStatus(): Promise<ModStatus>;
  chooseGame(path: string): Promise<void>;
  nameMod(name: string): Promise<void>;
  /** `replaceForeign` 은 다른 곳에서 만든 같은 이름의 모드를 옮겨 두고 만들지 */
  build(replaceForeign: boolean, onProgress: (done: number, total: number) => void): Promise<Built>;
  cancelBuild(): Promise<void>;
  restoreMod(): Promise<void>;
  /** 지금 게임 버전의 비교용 원본이 없으면 만든다. 다른 일과 같이 해도 된다 */
  prepareOriginals(): Promise<Originals>;
  deleteOriginal(version: string): Promise<Originals>;
  copy(text: string): Promise<void>;
  /** 고르지 않고 닫으면 빈 목록 */
  pick(what: 'archive' | 'folder' | 'picture' | 'game'): Promise<string[]>;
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
  /** 여러 스킨이 같은 곳을 다르게 바꿔 아래쪽 스킨의 것을 쓴 곳 */
  conflicts: number;
  /** 합치지 못한 파일. 이유가 같은 것끼리 모여 있다 */
  unmerged: { reason: string; files: string[] }[];
  millis: number;
  /** 실행 옵션을 새로 넣어야 한다 */
  newName: boolean;
  /** 다른 곳에서 만든 모드를 옮겨 둔 폴더 이름 */
  keptAs: string | null;
}

export interface Choice {
  index: number;
  name: string;
  replace: boolean;
  /** `Candidate.loose` 와 같은 순서로 넣을 폴더. 빼는 파일은 null */
  places: (string | null)[];
}
