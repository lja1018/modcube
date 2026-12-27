import { useEffect, useRef, useState } from 'react';
import type { Backend, Built, ModStatus, Picks, Review } from './backend.ts';
import { overlapText } from './built-text.ts';
import { ConflictDialog } from './ConflictDialog.tsx';
import { Dialog } from './Dialog.tsx';
import { OriginalsLine, useMissing, type OriginalsState } from './Originals.tsx';

const STATE: Record<ModStatus['state'], string> = {
  none: '모드 없음',
  current: '최신 상태',
  stale: '변경 사항 있음',
  foreign: '같은 이름의 다른 모드가 있음',
};

export function BuildPanel({ backend, status, on, run, say, chooseGame, onBusy, updating, originals }: {
  backend: Backend;
  status: ModStatus;
  /** 켜진 스킨을 목록 순서대로 */
  on: string[];
  /** 차례를 지켜 실행하고 목록과 상태를 다시 받는다 */
  run: (work?: () => Promise<unknown>) => Promise<void>;
  say: (text: string, bad?: boolean) => void;
  /** 게임 폴더가 아니면 던진다 */
  chooseGame: () => Promise<boolean>;
  onBusy: (busy: boolean) => void;
  /** 앱을 업데이트하는 중이라 만들 수 없다 */
  updating: boolean;
  originals: OriginalsState;
}) {
  const { game, state, risky } = status;
  const [name, setName] = useState(status.name);
  const [progress, setProgress] = useState<{ done: number; total: number } | null>(null);
  const [asking, setAsking] = useState(false);
  const [built, setBuilt] = useState<Built | null>(null);
  const [review, setReview] = useState<Review | null>(null);
  const [failed, setFailed] = useState('');
  // 맨 앞에 띄어쓰기가 한 칸 있어야 배틀넷 앱에서 적용된다
  const option = ` -mod ${status.name} -txt`;
  const busy = progress !== null;
  const cancelled = useRef(false);
  const missing = useMissing(originals);

  useEffect(() => setName(status.name), [status.name]);
  useEffect(() => onBusy(busy), [busy, onBusy]);

  const attempt = (work: () => Promise<unknown>) => run(work).catch((e) => say(String(e), true));

  // 이름을 고치다가 바로 만들기를 누르면, 이름이 저장된 뒤에 만든다. 저장하지 못했으면 만들지 않는다
  const naming = useRef<Promise<boolean>>(Promise.resolve(true));
  const saveName = async (): Promise<boolean> => {
    try {
      if (name.trim() !== status.name) await run(() => backend.nameMod(name));
      else setName(status.name);
      return true;
    } catch (e) {
      setName(status.name);
      say(String(e), true);
      return false;
    }
  };

  const build = async (picks: Picks | null) => {
    setAsking(false);
    setFailed('');
    if (!(await naming.current)) {
      naming.current = Promise.resolve(true);
      return;
    }
    setProgress({ done: 0, total: 0 });
    cancelled.current = false;
    const work = run(async () => {
      const made = await backend.build(state === 'foreign', picks, (done, total) => setProgress({ done, total }));
      if ('conflicts' in made) {
        setReview(made.conflicts);
        return;
      }
      setReview(null);
      const result = made.built;
      const seconds = (result.millis / 1000).toFixed(1);
      say(`모드 완성 (${seconds}초) · 스킨 ${result.skins}${overlapText(result)}`);
      if (result.newName || result.keptAs || result.unmerged.length > 0) setBuilt(result);
    });
    // 고르던 창이 있으면 그 안에 알려서 고른 것을 잃지 않게 한다. 직접 취소한 것은 오류가 아니다
    await work.catch((e) => (picks ? setFailed(String(e)) : say(String(e), !cancelled.current)));
    setProgress(null);
  };

  const stop = () => {
    cancelled.current = true;
    backend.cancelBuild().catch((e) => say(String(e), true));
  };

  const copyOption = () => backend.copy(option).then(() => say('복사됨'), (e) => say(String(e), true));

  return (
    <section className="build lines" aria-label="모드 만들기">
      {!game && (
        <div className="line">
          <span className="label">게임 폴더</span>
          <span className="warn">디아블로 2 레저렉션 폴더 선택</span>
          <button type="button" className="push" aria-label="게임 폴더 선택" onClick={() => chooseGame().catch((e) => say(String(e), true))}>
            선택
          </button>
        </div>
      )}
      {game && missing && <OriginalsLine state={originals} />}
      <div className="line">
        <label className="label" htmlFor="mod-name">
          모드 이름
        </label>
        <input
          id="mod-name"
          className="name"
          value={name}
          disabled={busy}
          spellCheck={false}
          onChange={(e) => setName(e.target.value)}
          onFocus={() => (naming.current = Promise.resolve(true))}
          onBlur={() => (naming.current = saveName())}
          onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
        />
        <span className="muted">실행 옵션</span>
        <code>{option}</code>
        <button type="button" onClick={() => void copyOption()}>
          복사
        </button>
      </div>
      <div className="line">
        {progress ? (
          <>
            <progress aria-label="모드 만들기 진행" max={progress.total || 1} value={progress.done} />
            <span className="muted">{progress.total > 0 ? `파일 ${progress.total}개 중 ${progress.done}개` : '준비 중…'}</span>
            <button type="button" onClick={stop}>
              중단
            </button>
          </>
        ) : (
          <>
            <span className={state === 'stale' || state === 'foreign' ? 'warn' : 'muted'}>{game && STATE[state]}</span>
            {status.canRestore && (
              <button type="button" className="push" disabled={updating} onClick={() => void attempt(() => backend.restoreMod().then(() => say('이전 모드 복원됨')))}>
                이전 모드 복원
              </button>
            )}
            <button
              type="button"
              className={status.canRestore ? 'primary' : 'primary push'}
              disabled={!game || on.length === 0 || updating}
              onClick={() => (risky.length > 0 || state === 'foreign' ? setAsking(true) : void build(null))}
            >
              모드 만들기
            </button>
          </>
        )}
      </div>

      {asking && (
        <Dialog title="확인" onClose={() => setAsking(false)}>
          {state === 'foreign' && (
            <p>
              <b>{status.name}</b> 모드가 이미 있습니다. 기존 모드는 이름을 바꿔 보관합니다.
            </p>
          )}
          {risky.length > 0 && (
            <p>
              게임 수치 변경: <b>{risky.join(', ')}</b>. 캐릭터가 바뀔 수 있으니 세이브를 백업하세요.
            </p>
          )}
          <div className="actions">
            <button type="button" autoFocus onClick={() => setAsking(false)}>
              취소
            </button>
            <button type="button" className="primary" onClick={() => void build(null)}>
              계속
            </button>
          </div>
        </Dialog>
      )}

      {review && (
        <ConflictDialog
          key={review.fingerprint}
          review={review}
          order={on}
          progress={progress}
          error={failed}
          backend={backend}
          onBuild={(picks) => void build(picks)}
          onStop={stop}
          onClose={() => setReview(null)}
        />
      )}

      {built && (
        <Dialog title="모드 완성" onClose={() => setBuilt(null)}>
          {built.keptAs && (
            <p>
              기존 모드는 <b>mods\{built.keptAs}</b> 폴더에 보관했습니다.
            </p>
          )}
          {built.unmerged.length > 0 && (
            <>
              <p>
                병합 실패 {built.unmerged.reduce((n, u) => n + u.files.length, 0)}개 · 아래쪽 스킨 적용
              </p>
              <ul>
                {built.unmerged.map(({ reason, files }) => (
                  <li key={reason}>
                    {reason}
                    <br />
                    <span className="muted">{files.join(', ')}</span>
                  </li>
                ))}
              </ul>
            </>
          )}
          {built.newName && (
            <>
              <p>배틀넷 실행 옵션</p>
              <ol>
                <li>
                  <code>{option}</code>{' '}
                  <button type="button" onClick={() => void copyOption()}>
                    복사
                  </button>
                </li>
                <li>배틀넷에서 디아블로 II: 레저렉션 선택</li>
                <li>플레이 버튼 옆 톱니바퀴 → 게임 설정</li>
                <li>추가 명령줄 인수 체크 → 붙여넣기</li>
              </ol>
              <p className="muted">모드 이름을 바꾸면 다시 입력</p>
            </>
          )}
          <div className="actions">
            <button type="button" className="primary" autoFocus onClick={() => setBuilt(null)}>
              확인
            </button>
          </div>
        </Dialog>
      )}
    </section>
  );
}
