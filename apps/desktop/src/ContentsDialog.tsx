import { useCallback, useEffect, useMemo, useState } from 'react';
import type { Backend, Contents, Group, Part } from './backend.ts';
import { findParts, withOut } from './contents.ts';
import { Dialog } from './Dialog.tsx';
import { GameText, Near, PictureView, usePlayer } from './preview.tsx';

/** 펼쳤을 때 한 번에 보이는 줄 수 */
const PAGE = 300;

/** 스킨이 바꾸는 것을 종류별로 보고, 체크를 꺼서 뺀다. 누를 때마다 바로 저장한다 */
export function ContentsDialog({ backend, name, run, onClose }: {
  backend: Backend;
  name: string;
  run: (work: () => Promise<unknown>) => Promise<void>;
  onClose: () => void;
}) {
  const [contents, setContents] = useState<Contents | null>(null);
  const [error, setError] = useState('');
  const [query, setQuery] = useState('');
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  const [limits, setLimits] = useState<ReadonlyMap<string, number>>(new Map());
  const player = usePlayer(setError);

  const load = useCallback(() => backend.contents(name).then(setContents, (e) => setError(String(e))), [backend, name]);
  useEffect(() => void load(), [load]);

  const groups = contents?.groups;
  const shown = useMemo(() => findParts(groups ?? [], query), [groups, query]);
  const gone = useMemo(() => (groups ?? []).flatMap((g) => g.parts.filter((p) => p.out)), [groups]);
  const risky = gone.filter((p) => p.added).length;
  const finding = query.trim() !== '';

  const exclude = (parts: Part[], out: boolean) => {
    const ids = parts.filter((p) => p.out !== out).map((p) => p.id);
    setError('');
    setContents((c) => c && { ...c, groups: withOut(c.groups, new Set(ids), out) });
    run(() => backend.exclude(name, ids, out)).catch((e) => {
      setError(String(e));
      // 저장하지 못했으면 실제 상태로 되돌린다
      void load();
    });
  };
  const toggle = (group: string) => {
    const next = new Set(opened);
    if (!next.delete(group)) next.add(group);
    setOpened(next);
  };

  const row = (p: Part) => (
    <li key={p.id} className={p.out ? 'out' : undefined}>
      <label title={p.id}>
        <input type="checkbox" checked={!p.out} onChange={() => exclude([p], !p.out)} />
        {p.kind === 'image' && <Near><PictureView id={p.id} load={() => backend.partImage(name, p.id)}>?</PictureView></Near>}
        <span className="what">
          {p.word ? <>{p.word.original !== null && <><span className="muted"><GameText text={p.word.original} /> → </span></>}<GameText text={p.word.text} /></> : p.name}
        </span>
      </label>
      {p.added && <small className="muted">스킨 전용</small>}
      {p.kind === 'sound' && (
        <button type="button" aria-label={`${p.name} 듣기`} onClick={() => void player.play(p.id, () => backend.partSound(name, p.id))}>
          {player.playing === p.id ? '정지' : '듣기'}
        </button>
      )}
    </li>
  );

  const section = (g: Group) => {
    const out = g.parts.filter((p) => p.out).length;
    const open = finding || opened.has(g.name);
    const limit = limits.get(g.name) ?? PAGE;
    return (
      <section key={g.name}>
        <h3>
          <input
            type="checkbox"
            aria-label={`${g.name} 전체`}
            checked={out === 0}
            ref={(el) => {
              if (el) el.indeterminate = out > 0 && out < g.parts.length;
            }}
            onChange={() => exclude(g.parts, out === 0)}
          />
          <button type="button" aria-expanded={open} onClick={() => !finding && toggle(g.name)}>
            {g.name}
            <span className="muted">{g.parts.length.toLocaleString()}개{finding && ' 찾음'}</span>
            {out > 0 && <span className="warn">{out === g.parts.length ? '모두 제외' : `${out.toLocaleString()}개 제외`}</span>}
            {!finding && <span className="arrow">{open ? '▾' : '▸'}</span>}
          </button>
        </h3>
        {open && <ul>{g.parts.slice(0, limit).map(row)}</ul>}
        {open && g.parts.length > limit && (
          <p className="more">
            <button type="button" onClick={() => setLimits(new Map(limits).set(g.name, limit + PAGE))}>
              더 보기 ({(g.parts.length - limit).toLocaleString()}개 남음)
            </button>
          </p>
        )}
      </section>
    );
  };

  return (
    <Dialog title={`${name}`} size="full" onClose={onClose}>
      <p className="muted">체크를 끄면 모드에서 제외합니다.</p>
      <div className="filters">
        <input type="search" className="name" aria-label="찾기" placeholder="찾기" value={query} onChange={(e) => setQuery(e.target.value)} />
        <button type="button" disabled={gone.length === 0} onClick={() => exclude(gone, false)}>모두 선택</button>
      </div>
      {contents?.needsOriginal && <p className="warn">게임 원본이 없어 문구를 하나씩 제외할 수 없습니다. 게임 폴더를 먼저 선택해 주세요.</p>}
      {error && <p className="err" role="alert">{error}</p>}
      <div className="scroller contents">
        {shown.map(section)}
        {!contents && !error && <p className="muted none">불러오는 중…</p>}
        {contents && shown.length === 0 && <p className="muted none">{finding ? '검색 결과 없음' : '파일 없음'}</p>}
      </div>
      {risky > 0 && <p className="warn" style={{ margin: '10px 0 0' }}>스킨이 새로 추가한 파일이나 문구 {risky.toLocaleString()}개를 제외했습니다. 스킨이 깨져 보이면 다시 체크해 주세요.</p>}
      <div className="actions">
        <span className="muted" role="status">{gone.length > 0 ? `${gone.length.toLocaleString()}개 제외됨` : ''}</span>
        <button type="button" className="primary" onClick={onClose}>닫기</button>
      </div>
    </Dialog>
  );
}
