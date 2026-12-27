import { useCallback, useEffect, useRef, useState } from 'react';
import type { Backend, ModStatus, Originals } from './backend.ts';
import { Dialog } from './Dialog.tsx';

export interface OriginalsState {
  /** 준비하는 중이면 null */
  info: Originals | null;
  prepare: () => Promise<Originals>;
  remove: (version: string) => Promise<void>;
}

/** 앱을 켰을 때와 게임 폴더나 버전이 바뀌었을 때 비교용 원본을 뒤에서 준비한다 */
export function useOriginals(backend: Backend, game: ModStatus['game']): OriginalsState {
  const [info, setInfo] = useState<Originals | null>(null);
  const latest = useRef(0);
  // 그사이 게임이 바뀌었으면 늦게 온 답은 버린다
  const show = useCallback(async (work: Promise<Originals>) => {
    const id = ++latest.current;
    const got = await work;
    if (id === latest.current) setInfo(got);
    return got;
  }, []);
  const prepare = useCallback(() => {
    setInfo(null);
    const failed = (e: unknown): Originals => ({ current: null, missing: 0, kept: [], error: String(e) });
    return show(backend.prepareOriginals().catch(failed));
  }, [backend, show]);
  const remove = useCallback(async (version: string) => void (await show(backend.deleteOriginal(version))), [backend, show]);

  const path = game?.path;
  const version = game?.version;
  useEffect(() => {
    if (path !== undefined) void prepare();
  }, [path, version, prepare]);
  return { info, prepare, remove };
}

const size = (bytes: number) => `${Math.max(1, Math.round(bytes / 1e6))}MB`;

/** 지금 버전의 원본이 없는지. 다시 읽는 동안에는 전의 답을 그대로 둔다 */
export function useMissing({ info }: OriginalsState): boolean {
  const [missing, setMissing] = useState(false);
  useEffect(() => {
    if (info) setMissing(!info.kept.some((k) => k.version === info.current));
  }, [info]);
  return missing;
}

/** 게임 폴더 아래 한 줄. 누르면 버전별로 볼 수 있다 */
export function OriginalsLine({ state }: { state: OriginalsState }) {
  const [open, setOpen] = useState(false);
  const { info } = state;
  const now = info?.kept.find((k) => k.version === info.current);
  return (
    <div className="line">
      <span className="label">게임 원본</span>
      {!info ? (
        <span className="muted" role="status">읽는 중…</span>
      ) : (
        <button type="button" className={now ? 'link quiet' : 'link warn'} onClick={() => setOpen(true)}>
          {now
            ? `${now.version} · ${size(now.bytes)}`
            : info.error
              ? '읽지 못함 (이유 보기)'
              : '없음'}
        </button>
      )}
      {open && <OriginalsDialog state={state} onClose={() => setOpen(false)} />}
    </div>
  );
}

function OriginalsDialog({ state: { info, prepare, remove }, onClose }: { state: OriginalsState; onClose: () => void }) {
  const [asking, setAsking] = useState<string | null>(null);
  const [error, setError] = useState('');
  const ready = info?.kept.some((k) => k.version === info.current);

  const erase = async (version: string) => {
    setAsking(null);
    setError('');
    await remove(version).catch((e) => setError(String(e)));
  };

  return (
    <Dialog title="게임 원본" onClose={onClose}>
      <p>스킨을 합칠 때 비교하는 게임 파일입니다. 게임이 업데이트되면 자동으로 새로 저장합니다.</p>
      {!info && <p className="muted" role="status">읽는 중…</p>}
      {info?.error && <p className="err" role="alert">{info.error}</p>}
      {error && <p className="err" role="alert">{error}</p>}
      {info && ready && info.missing > 0 && <p className="warn">게임 파일 {info.missing}개를 읽지 못했습니다. 앱을 다시 켜면 재시도합니다.</p>}
      {info && info.kept.length > 0 && (
        <ul className="overlaps">
          {info.kept.map(({ version, bytes }) => (
            <li key={version}>
              <span>
                {version} <span className="muted">{version === info.current ? '현재 버전 · ' : ''}{size(bytes)}</span>
              </span>
              <button type="button" disabled={asking === version} onClick={() => setAsking(version)}>
                지우기
              </button>
            </li>
          ))}
        </ul>
      )}
      {asking !== null && (
        <p className="warn" role="alert">
          {asking === info?.current
            ? `${asking} 원본을 지울까요? 앱을 다시 켜면 새로 저장합니다.`
            : `${asking} 원본을 지울까요? 예전 버전이라 복구할 수 없습니다.`}
        </p>
      )}
      <div className="actions">
        {asking !== null ? (
          <>
            <button type="button" autoFocus onClick={() => setAsking(null)}>
              취소
            </button>
            <button type="button" className="danger" onClick={() => void erase(asking)}>
              지우기
            </button>
          </>
        ) : (
          <>
            {info && !ready && (
              <button type="button" onClick={() => void prepare()}>
                다시 시도
              </button>
            )}
            <button type="button" className="primary" autoFocus onClick={onClose}>
              닫기
            </button>
          </>
        )}
      </div>
    </Dialog>
  );
}
