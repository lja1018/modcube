import { useEffect, useRef, useState } from 'react';
import type { Backend, Built, ModStatus, Picks, Review } from './backend.ts';
import { overlapText } from './built-text.ts';
import { ConflictDialog } from './ConflictDialog.tsx';
import { CustomLines } from './CustomLines.tsx';
import { Dialog } from './Dialog.tsx';
import { OriginalsLine, type OriginalsState } from './Originals.tsx';

const STATE: Record<ModStatus['state'], string> = {
  none: '만든 모드가 없습니다',
  current: '모드가 최신 상태입니다',
  stale: '바뀐 것이 있습니다. 모드를 다시 만들어 주세요',
  foreign: '같은 이름의 다른 모드가 있습니다',
};

export function BuildPanel({ backend, status, on, run, say, originals }: {
  backend: Backend;
  status: ModStatus;
  /** 켜진 스킨을 목록 순서대로 */
  on: string[];
  /** 차례를 지켜 실행하고 목록과 상태를 다시 받는다 */
  run: (work?: () => Promise<unknown>) => Promise<void>;
  say: (text: string, bad?: boolean) => void;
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

  useEffect(() => setName(status.name), [status.name]);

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

  const chooseGame = async () => {
    try {
      const [path] = await backend.pick('game');
      if (path !== undefined) await run(() => backend.chooseGame(path));
    } catch (e) {
      say(String(e), true);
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
      say(`스킨 ${result.skins}개로 모드를 만들었습니다 (${seconds}초).${overlapText(result)}`);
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

  const copyOption = () => backend.copy(option).then(() => say('실행 옵션을 복사했습니다'), (e) => say(String(e), true));

  return (
    <section className="build" aria-label="모드 만들기">
      <CustomLines backend={backend} custom={status.custom} busy={busy} run={run} />
      <div className="line">
        <span className="label">게임 폴더</span>
        {game ? (
          <span className="path" title={game.path}>
            {game.path}
            {game.version && <span className="muted"> · 게임 버전 {game.version}</span>}
          </span>
        ) : (
          <span className="warn">디아블로 2 레저렉션이 설치된 폴더를 골라 주세요</span>
        )}
        <button type="button" className="push" disabled={busy} onClick={() => void chooseGame()}>
          {game ? '다른 폴더 고르기' : '폴더 고르기'}
        </button>
      </div>
      {game && <OriginalsLine state={originals} />}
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
              취소
            </button>
          </>
        ) : (
          <>
            <span className={state === 'stale' || state === 'foreign' ? 'warn' : 'muted'}>{game && STATE[state]}</span>
            {status.canRestore && (
              <button type="button" className="push" onClick={() => void attempt(() => backend.restoreMod().then(() => say('이전 모드로 되돌렸습니다')))}>
                이전 모드로 되돌리기
              </button>
            )}
            <button
              type="button"
              className={status.canRestore ? 'primary' : 'primary push'}
              disabled={!game || on.length === 0}
              onClick={() => (risky.length > 0 || state === 'foreign' ? setAsking(true) : void build(null))}
            >
              모드 만들기
            </button>
          </>
        )}
      </div>

      {asking && (
        <Dialog title="만들기 전에 확인해 주세요" onClose={() => setAsking(false)}>
          {state === 'foreign' && (
            <p>
              <b>{status.name}</b> 이라는 다른 모드가 있습니다. 계속하면 그 모드는 다른 이름으로 옮겨 둡니다. 지우지는 않습니다.
            </p>
          )}
          {risky.length > 0 && (
            <p>
              <b>{risky.join(', ')}</b> 스킨은 게임 수치가 든 파일을 바꿉니다. 쓰던 캐릭터에 영향이 있을 수 있으니 세이브 폴더를 먼저 복사해 두세요.
            </p>
          )}
          <div className="actions">
            <button type="button" autoFocus onClick={() => setAsking(false)}>
              취소
            </button>
            <button type="button" className="primary" onClick={() => void build(null)}>
              계속 만들기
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
        <Dialog title="모드를 만들었습니다" onClose={() => setBuilt(null)}>
          {built.keptAs && (
            <p>
              원래 있던 모드는 게임 폴더의 <b>mods\{built.keptAs}</b> 로 옮겨 두었습니다.
            </p>
          )}
          {built.unmerged.length > 0 && (
            <>
              <p>
                파일 {built.unmerged.reduce((n, u) => n + u.files.length, 0)}개는 합치지 못해 아래쪽 스킨 것만 넣었습니다. 위쪽 스킨이 바꾼 것은 게임에 나오지 않습니다.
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
              <p>배틀넷 앱에 실행 옵션을 넣어야 모드가 켜집니다.</p>
              <ol>
                <li>
                  <code>{option}</code>{' '}
                  <button type="button" onClick={() => void copyOption()}>
                    복사
                  </button>
                </li>
                <li>배틀넷 앱에서 디아블로 II: 레저렉션을 고릅니다</li>
                <li>플레이 버튼 옆의 톱니바퀴를 누르고 게임 설정을 엽니다</li>
                <li>추가 명령줄 인수를 체크하고 복사한 것을 붙여 넣습니다</li>
              </ol>
              <p className="muted">한 번만 넣으면 됩니다. 모드 이름을 바꾸면 다시 넣어 주세요.</p>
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
