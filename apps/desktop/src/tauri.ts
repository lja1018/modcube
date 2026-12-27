import { Channel, invoke } from '@tauri-apps/api/core';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';
import type { Backend } from './backend.ts';

const FILTERS = {
  archive: [{ name: 'zip, mpq 파일', extensions: ['zip', 'mpq'] }],
  picture: [{ name: '그림', extensions: ['png', 'jpg', 'jpeg', 'jfif', 'gif', 'webp', 'bmp'] }],
};

export const tauriBackend: Backend = {
  list: () => invoke('list_skins'),
  enable: (name, enabled) => invoke('enable_skin', { name, enabled }),
  move: (name, to) => invoke('move_skin', { name, to }),
  rename: (name, newName) => invoke('rename_skin', { name, newName }),
  describe: (name, description) => invoke('describe_skin', { name, description }),
  picture: async (name) => new Blob([await invoke<ArrayBuffer>('skin_picture', { name })]),
  setPicture: (name, path) => invoke('set_skin_picture', { name, path }),
  remove: (name) => invoke('delete_skin', { name }),
  openFolder: (name) => invoke('open_skin_folder', { name }),
  inspect: (path) => invoke('inspect_import', { path }),
  commit: (id, choices) => invoke('commit_import', { id, choices }),
  cancel: (id) => invoke('cancel_import', { id }),

  modStatus: () => invoke('mod_status'),
  chooseGame: (path) => invoke('choose_game', { path }),
  nameMod: (name) => invoke('name_mod', { name }),
  build: (replaceForeign, picks, onProgress) =>
    invoke('build_mod', { replaceForeign, picks, progress: new Channel<[number, number]>(([done, total]) => onProgress(done, total)) }),
  settled: () => invoke('settled_words'),
  async image(file, skin) {
    const got = await invoke<ArrayBuffer>('conflict_image', { file, skin });
    if (got.byteLength === 0) return null;
    const [width, height, frames] = new Uint32Array(got, 0, 3) as unknown as [number, number, number];
    return { width, height, frames, pixels: new Uint8ClampedArray(got, 12) };
  },
  cancelBuild: () => invoke('cancel_build'),
  restoreMod: () => invoke('restore_mod'),
  prepareOriginals: () => invoke('prepare_originals'),
  deleteOriginal: (version) => invoke('delete_original', { version }),
  copy: (text) => writeText(text),

  async pick(what) {
    const got =
      what === 'folder' || what === 'game'
        ? await open({ directory: true, multiple: what === 'folder' })
        : await open({ multiple: what === 'archive', filters: FILTERS[what] });
    return got === null ? [] : [got].flat();
  },

  onDrop({ hover, drop }) {
    let stopped = false;
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (stopped) return;
      if (payload.type === 'enter') hover(true);
      else if (payload.type === 'leave') hover(false);
      else if (payload.type === 'drop') {
        hover(false);
        drop(payload.paths);
      }
    });
    return () => {
      stopped = true;
      void listening.then((stop) => stop());
    };
  },
};
