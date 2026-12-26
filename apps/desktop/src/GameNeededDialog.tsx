import { useCallback, useEffect, useRef, useState } from 'react';
import { Dialog } from './Dialog.tsx';
import type { OriginalsState } from './Originals.tsx';

/** 게임 파일 목록이 있어야 살펴볼 수 있는 파일을 받았을 때. 목록이 준비되면 저절로 이어 간다 */
export function GameNeededDialog({ file, prepare, chooseGame, onReady, onCancel }: {
  file: string;
  prepare: OriginalsState['prepare'];
  /** 폴더를 고르지 않고 닫으면 false. 게임 폴더가 아니면 던진다 */
  chooseGame: () => Promise<boolean>;
  onReady: () => void;
  onCancel: () => void;
}) {
  const [busy, setBusy] = useState(true);
  const [error, setError] = useState('');
  // 닫은 뒤에 늦게 온 답으로 이어 가지 않게 한다
  const live = useRef(false);
  const ready = useRef(onReady);
  ready.current = onReady;

  const go = useCallback(async () => {
    setBusy(true);
    setError('');
    const got = await prepare();
    if (!live.current) return;
    if (got.kept.length > 0) return ready.current();
    setError(got.error ?? '');
    setBusy(false);
  }, [prepare]);

  useEffect(() => {
    live.current = true;
    void go();
    return () => void (live.current = false);
  }, [go]);

  const choose = async () => {
    try {
      if (await chooseGame()) await go();
    } catch (e) {
      setError(String(e));
    }
  };

  return (
    <Dialog title="게임 파일 목록이 필요합니다" onClose={onCancel}>
      <p>
        <b>{file}</b> 에는 폴더 없이 파일만 들어 있습니다. 어디에 넣을지 찾으려면 설치된 게임의 파일 목록과 비교해야 합니다.
      </p>
      {busy ? (
        <p className="muted" role="status">게임 파일 목록을 준비하는 중입니다. 끝나면 저절로 이어집니다…</p>
      ) : (
        <p>디아블로 2 레저렉션이 설치된 폴더를 골라 주세요. 목록이 준비되면 이 파일을 이어서 살펴봅니다.</p>
      )}
      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions">
        <button type="button" onClick={onCancel}>
          이 파일은 추가하지 않기
        </button>
        {!busy && error && (
          <button type="button" onClick={() => void go()}>
            다시 해 보기
          </button>
        )}
        {!busy && (
          <button type="button" className="primary" autoFocus onClick={() => void choose()}>
            게임 폴더 고르기
          </button>
        )}
      </div>
    </Dialog>
  );
}
