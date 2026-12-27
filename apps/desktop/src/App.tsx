import { useCallback, useEffect, useRef, useState } from 'react';
import type { Backend, Choice, Inspection, ModStatus, Skin } from './backend.ts';
import { AppVersion } from './AppVersion.tsx';
import { BuildPanel } from './BuildPanel.tsx';
import { ContentsDialog } from './ContentsDialog.tsx';
import { DeleteDialog, OverlapDialog, PictureDialog, TextDialog } from './dialogs.tsx';
import { GameNeededDialog } from './GameNeededDialog.tsx';
import { ImportDialog } from './ImportDialog.tsx';
import { useOriginals } from './Originals.tsx';
import { moved } from './order.ts';
import { SettingsDialog } from './SettingsDialog.tsx';
import { SkinTable, type Action } from './SkinTable.tsx';

interface Notice {
  id: number;
  bad: boolean;
  text: string;
}

interface Asking {
  inspection: Inspection;
  /** 넣었거나 취소했으면 부른다. 다음 파일로 넘어간다 */
  done: () => void;
}

interface NeedingGame {
  file: string;
  /** 목록이 준비됐으면 true, 이 파일을 그만두면 false */
  done: (ready: boolean) => void;
}

export function App({ backend }: { backend: Backend }) {
  const [skins, setSkins] = useState<Skin[] | null>(null);
  const [status, setStatus] = useState<ModStatus | null>(null);
  const [notices, setNotices] = useState<Notice[]>([]);
  const [checking, setChecking] = useState('');
  const [asking, setAsking] = useState<Asking | null>(null);
  const [needing, setNeeding] = useState<NeedingGame | null>(null);
  const [open, setOpen] = useState<{ action: Action; skin: Skin } | null>(null);
  const [deleting, setDeleting] = useState<string[] | null>(null);
  const [settings, setSettings] = useState(false);
  const [building, setBuilding] = useState(false);
  const [updating, setUpdating] = useState(false);
  const [hover, setHover] = useState(false);

  const noticeId = useRef(0);
  const say = useCallback((text: string, bad = false) => {
    const id = ++noticeId.current;
    setNotices((all) => [...all, { id, bad, text }]);
    if (!bad) setTimeout(() => setNotices((all) => all.filter((n) => n.id !== id)), 5000);
  }, []);

  // 바꾸는 일은 하나씩 차례로 하고, 밀린 일이 없을 때만 목록을 다시 받는다 (빠르게 누를 때 예전 상태로 깜빡이지 않게)
  const tail = useRef<Promise<unknown>>(Promise.resolve());
  const waiting = useRef(0);
  const run = useCallback(
    (work?: () => Promise<unknown>): Promise<void> => {
      waiting.current++;
      const result = tail.current.then(async () => {
        try {
          await work?.();
        } finally {
          waiting.current--;
          if (waiting.current === 0) {
            try {
              const list = await backend.list();
              if (waiting.current === 0) setSkins(list);
              const now = await backend.modStatus();
              if (waiting.current === 0) setStatus(now);
            } catch (e) {
              setSkins((old) => old ?? []);
              say(String(e), true);
            }
          }
        }
      });
      tail.current = result.catch(() => {});
      return result;
    },
    [backend, say],
  );
  const runOrSay = useCallback((work?: () => Promise<unknown>) => run(work).catch((e) => say(String(e), true)), [run, say]);

  const originals = useOriginals(backend, status?.game ?? null);
  // 비교용 원본이 생기거나 없어지면 만들어 둔 모드가 지금과 달라질 수 있다
  useEffect(() => {
    if (originals.info) void runOrSay();
  }, [originals.info, runOrSay]);

  // 여러 개를 받으면 하나씩 확인받는다
  const queue = useRef<string[]>([]);
  const importing = useRef(false);
  const receive = useCallback(
    async (paths: string[]) => {
      queue.current.push(...paths);
      if (importing.current) return;
      importing.current = true;
      for (let path = queue.current.shift(); path !== undefined; path = queue.current.shift()) {
        const file = path.split(/[/\\]/).pop() || path;
        setChecking(file);
        try {
          let inspection = await backend.inspect(path);
          if (inspection.needsGame) {
            setChecking('');
            const ready = await new Promise<boolean>((done) => setNeeding({ file, done }));
            setNeeding(null);
            if (!ready) continue;
            setChecking(file);
            inspection = await backend.inspect(path);
            if (inspection.needsGame) throw '게임 파일 목록 읽기 실패. 앱을 다시 켜 주세요';
          }
          setChecking('');
          await new Promise<void>((done) => setAsking({ inspection, done }));
          setAsking(null);
        } catch (e) {
          say(`${file}: ${String(e)}`, true);
        }
      }
      setChecking('');
      importing.current = false;
    },
    [backend, say],
  );

  useEffect(() => void runOrSay(), [runOrSay]);
  useEffect(() => backend.onDrop({ hover: setHover, drop: (paths) => void (updating || receive(paths)) }), [backend, receive, updating]);

  const pickAndReceive = (what: 'archive' | 'folder') =>
    backend.pick(what).then(receive, (e) => say(String(e), true));

  const pickPicture = async (skin: Skin): Promise<boolean> => {
    try {
      const [path] = await backend.pick('picture');
      if (path === undefined) return false;
      await run(() => backend.setPicture(skin.name, path));
      return true;
    } catch (e) {
      say(String(e), true);
      return false;
    }
  };

  const chooseGame = async (): Promise<boolean> => {
    const [path] = await backend.pick('game');
    if (path === undefined) return false;
    await run(() => backend.chooseGame(path));
    return true;
  };

  const commit = async (inspection: Inspection, choices: Choice[], done: () => void) => {
    let names: string[] = [];
    await run(async () => {
      names = await backend.commit(inspection.id, choices);
    });
    say(names.length === 1 ? `${names[0]} 추가됨` : `스킨 ${names.length}개 추가됨`);
    done();
  };

  const act = (action: Action, skin: Skin) => {
    if (action === 'folder') backend.openFolder(skin.name).catch((e) => say(String(e), true));
    else if (action === 'setPicture') void pickPicture(skin);
    else setOpen({ action, skin });
  };

  const enable = (names: string[], enabled: boolean) => {
    setSkins((all) => all && all.map((s) => (names.includes(s.name) ? { ...s, enabled } : s)));
    void runOrSay(() => backend.enable(names, enabled));
  };
  const move = (names: string[], to: number) => {
    setSkins((all) => all && moved(all, (s) => names.includes(s.name), to));
    void runOrSay(() => backend.move(names, to));
  };

  const close = () => setOpen(null);
  const names = skins?.map((s) => s.name) ?? [];

  return (
    <>
      <header>
        <h1>모드큐브</h1>
        <AppVersion backend={backend} blocked={building || checking !== ''} onReceiving={setUpdating} say={say} />
        <button type="button" className="primary" disabled={updating} onClick={() => pickAndReceive('archive')}>
          파일 추가
        </button>
        <button type="button" disabled={updating} onClick={() => pickAndReceive('folder')}>
          폴더 추가
        </button>
        <button type="button" onClick={() => void runOrSay()}>
          새로고침
        </button>
        <button type="button" disabled={!status || building || updating} onClick={() => setSettings(true)}>
          설정
        </button>
        <span className="muted" role="status">
          {checking ? `${checking} 확인 중…` : skins && skins.length > 0 && `사용 ${skins.filter((s) => s.enabled).length} / ${skins.length}`}
        </span>
      </header>

      {notices.length > 0 && (
        <ul className="notices">
          {notices.map((n) => (
            <li key={n.id} className={n.bad ? 'bad' : undefined} role={n.bad ? 'alert' : 'status'}>
              <span>{n.text}</span>
              <button type="button" className="link" aria-label="알림 닫기" onClick={() => setNotices(notices.filter((o) => o.id !== n.id))}>
                ✕
              </button>
            </li>
          ))}
        </ul>
      )}

      {skins?.length === 0 && (
        <main className="empty">
          <p>스킨 없음</p>
          <p className="muted">
            zip, mpq, 폴더 끌어다 놓기
          </p>
        </main>
      )}
      {skins && skins.length > 0 && <SkinTable skins={skins} onEnable={enable} onMove={move} onDelete={setDeleting} onAction={act} />}
      {skins && skins.length > 0 && status && <BuildPanel backend={backend} status={status} on={skins.filter((s) => s.enabled).map((s) => s.name)} run={run} say={say} chooseGame={chooseGame} onBusy={setBuilding} updating={updating} originals={originals} />}

      {hover && !updating && <div className="drop-here">놓으면 추가</div>}

      {needing && (
        <GameNeededDialog
          key={needing.file}
          file={needing.file}
          prepare={originals.prepare}
          chooseGame={chooseGame}
          onReady={() => needing.done(true)}
          onCancel={() => needing.done(false)}
        />
      )}
      {asking && (
        <ImportDialog
          key={asking.inspection.id}
          inspection={asking.inspection}
          existing={names}
          onImport={(choices) => commit(asking.inspection, choices, asking.done)}
          onCancel={() => {
            backend.cancel(asking.inspection.id).catch((e) => say(String(e), true));
            asking.done();
          }}
        />
      )}
      {open?.action === 'rename' && (
        <TextDialog title="이름 수정" label="이름" value={open.skin.name} onClose={close} onSave={(t) => run(() => backend.rename(open.skin.name, t))} />
      )}
      {open?.action === 'describe' && (
        <TextDialog
          title="설명 수정"
          label="설명"
          value={open.skin.description}
          onClose={close}
          onSave={(t) => run(() => backend.describe(open.skin.name, t))}
        />
      )}
      {deleting && (
        <DeleteDialog
          names={deleting}
          onClose={() => setDeleting(null)}
          onDelete={() => {
            setDeleting(null);
            void runOrSay(() => backend.remove(deleting));
          }}
        />
      )}
      {settings && status && (
        <SettingsDialog backend={backend} status={status} run={run} chooseGame={chooseGame} originals={originals} onClose={() => setSettings(false)} />
      )}
      {open?.action === 'overlaps' && <OverlapDialog skin={open.skin} onClose={close} />}
      {open?.action === 'contents' && <ContentsDialog backend={backend} name={open.skin.name} run={run} onClose={close} />}
      {open?.action === 'picture' && (
        <PictureDialog name={open.skin.name} load={() => backend.picture(open.skin.name)} onChange={() => pickPicture(open.skin)} onClose={close} />
      )}
    </>
  );
}
