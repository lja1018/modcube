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
    <Dialog title="게임 폴더 필요" onClose={onCancel}>
      <p>
        <b>{file}</b> 에 폴더 정보가 없어 게임 파일과 비교해야 합니다.
      </p>
      {busy ? (
        <p className="muted" role="status">게임 파일 읽는 중…</p>
      ) : (
        <p>디아블로 2 레저렉션 폴더를 선택해 주세요.</p>
      )}
      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions">
        <button type="button" onClick={onCancel}>
          취소
        </button>
        {!busy && error && (
          <button type="button" onClick={() => void go()}>
            다시 시도
          </button>
        )}
        {!busy && (
          <button type="button" className="primary" autoFocus onClick={() => void choose()}>
            폴더 선택
          </button>
        )}
      </div>
    </Dialog>
  );
}
