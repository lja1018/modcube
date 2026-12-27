import { useState } from 'react';
import type { Backend, ModStatus } from './backend.ts';
import { CustomLines } from './CustomLines.tsx';
import { Dialog } from './Dialog.tsx';
import { OriginalsLine, type OriginalsState } from './Originals.tsx';

/** 자주 바꾸지 않는 것. 룬 소리, 글꼴, 게임 폴더, 게임 원본 */
export function SettingsDialog({ backend, status: { game, custom }, run, chooseGame, originals, onClose }: {
  backend: Backend;
  status: ModStatus;
  run: (work?: () => Promise<unknown>) => Promise<void>;
  /** 게임 폴더가 아니면 던진다 */
  chooseGame: () => Promise<boolean>;
  originals: OriginalsState;
  onClose: () => void;
}) {
  const [error, setError] = useState('');
  const choose = () => {
    setError('');
    chooseGame().catch((e) => setError(String(e)));
  };
  return (
    <Dialog title="설정" size="wide" onClose={onClose}>
      <div className="lines">
        <CustomLines backend={backend} custom={custom} run={run} />
        <div className="line">
          <span className="label">게임 폴더</span>
          {game ? (
            <span className="path" title={game.path}>
              {game.path}
              {game.version && <span className="muted"> · {game.version}</span>}
            </span>
          ) : (
            <span className="warn">없음</span>
          )}
          <button type="button" className="push" aria-label="게임 폴더 선택" onClick={choose}>
            {game ? '변경' : '선택'}
          </button>
        </div>
        {game && <OriginalsLine state={originals} />}
      </div>
      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions">
        <button type="button" className="primary" autoFocus onClick={onClose}>
          닫기
        </button>
      </div>
    </Dialog>
  );
}
