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

/** 게임 폴더 아래 한 줄. 누르면 버전별로 볼 수 있다 */
export function OriginalsLine({ state }: { state: OriginalsState }) {
  const [open, setOpen] = useState(false);
  const { info } = state;
  const now = info?.kept.find((k) => k.version === info.current);
  return (
    <div className="line">
      <span className="label" />
      {!info ? (
        <span className="muted" role="status">비교용 게임 원본을 준비하는 중입니다…</span>
      ) : (
        <button type="button" className={now ? 'link quiet' : 'link warn'} onClick={() => setOpen(true)}>
          {now
            ? `비교용 게임 원본: ${now.version} 준비됨 (${size(now.bytes)})`
            : info.error
              ? '비교용 게임 원본을 준비하지 못했습니다. 이유 보기'
              : '비교용 게임 원본이 아직 없습니다'}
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
    <Dialog title="비교용 게임 원본" onClose={onClose}>
      <p>스킨이 게임의 어디를 바꿨는지 비교할 때 쓰는 원본입니다. 게임이 업데이트되면 새 버전을 자동으로 준비하고, 예전 버전도 남겨 둡니다.</p>
      {!info && <p className="muted" role="status">준비하는 중입니다…</p>}
      {info?.error && <p className="err" role="alert">{info.error}</p>}
      {error && <p className="err" role="alert">{error}</p>}
      {info && ready && info.missing > 0 && <p className="warn">게임 파일 {info.missing}개는 읽지 못해 빠져 있습니다. 앱을 다시 켜면 한 번 더 읽어 봅니다.</p>}
      {info && info.kept.length > 0 && (
        <ul className="overlaps">
          {info.kept.map(({ version, bytes }) => (
            <li key={version}>
              <span>
                {version} <span className="muted">{version === info.current ? '지금 게임 버전 · ' : ''}{size(bytes)}</span>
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
            ? `${asking} 원본을 지울까요? 앱을 다시 켜면 게임에서 읽어 다시 준비합니다.`
            : `${asking} 원본을 지울까요? 예전 버전이라 지우면 다시 만들 수 없습니다.`}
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
                지금 준비하기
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
