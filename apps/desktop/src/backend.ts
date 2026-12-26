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
  /** 고르지 않고 닫으면 빈 목록 */
  pick(what: 'zip' | 'folder' | 'picture'): Promise<string[]>;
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
}

export interface Inspection {
  id: number;
  source: string;
  candidates: Candidate[];
}

export interface Choice {
  index: number;
  name: string;
  replace: boolean;
}
