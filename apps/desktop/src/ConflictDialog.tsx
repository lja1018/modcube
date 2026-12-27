import { useDeferredValue, useEffect, useMemo, useRef, useState, type RefObject } from 'react';
import type { Cells, Picks, Review } from './backend.ts';
import { chooseAll, colored, filterRows, pairsOf, resultOf, rowsOf, sameSlots, skinsOf, toPicks, valueOf, type Choices, type Filter, type Row } from './conflicts.ts';
import { Dialog } from './Dialog.tsx';

/** 한 줄의 높이. `styles.css` 의 `.conflicts td` 와 같아야 한다 */
const HEIGHT = 34;
const NONE: Choices = new Map();
const LANGS: Record<string, string> = {
  koKR: '한국어', enUS: '영어', jaJP: '일본어', zhCN: '중국어(간체)', zhTW: '중국어(번체)', deDE: '독일어', frFR: '프랑스어', esES: '스페인어',
  esMX: '스페인어(중남미)', itIT: '이탈리아어', plPL: '폴란드어', ptBR: '포르투갈어', ruRU: '러시아어',
};
const langName = (lang: string) => LANGS[lang] ?? lang;
const fileName = (file: string) => file.replace(/^local\/lng\//i, '').replace(/^strings\//i, '');
const distinct = (all: string[]) => [...new Set(all)];

function GameText({ text }: { text: string }) {
  if (!text) return <span className="muted">(빈 글자)</span>;
  return colored(text).map((p, n) => <span key={n} style={{ color: p.color }}>{p.text}</span>);
}

/** 여러 스킨이 다르게 바꾼 글자를 고르는 창 */
export function ConflictDialog({ review, order, progress, error, loadSettled, onBuild, onStop, onClose }: {
  review: Review;
  /** 켜진 스킨을 목록 순서대로 */
  order: string[];
  /** 만드는 중이면 끝낸 파일 수 */
  progress: { done: number; total: number } | null;
  error: string;
  /** 충돌 없이 합친 글자. 많아서 볼 때만 받는다 */
  loadSettled: () => Promise<Cells[]>;
  onBuild: (picks: Picks) => void;
  onStop: () => void;
  onClose: () => void;
}) {
  const conflicts = useMemo(() => rowsOf(review.files, true), [review]);
  const [settled, setSettled] = useState<Row[] | null>(null);
  const [showing, setShowing] = useState(false);
  const [filter, setFilter] = useState<Filter>({ query: '', file: '', lang: '', pair: null });
  // 고를 때마다 앞의 상태를 쌓아 두고, 되돌리면 하나씩 뺀다
  const [history, setHistory] = useState<Choices[]>([NONE]);
  const choices = history.at(-1)!;
  const [focused, setFocused] = useState<Row | null>(conflicts[0] ?? null);
  const [note, setNote] = useState('');
  const typing = useRef(false);
  const list = useRef<HTMLDivElement>(null);
  const find = useRef<HTMLInputElement>(null);
  const byKey = useRef(false);
  const busy = progress !== null;

  const rows = useMemo(() => (showing && settled ? [...conflicts, ...settled] : conflicts), [conflicts, settled, showing]);
  const skins = useMemo(() => skinsOf(rows, order), [rows, order]);
  const pairs = useMemo(() => pairsOf(conflicts, skinsOf(conflicts, order)), [conflicts, order]);
  const wanted = useDeferredValue(filter);
  const shown = useMemo(() => filterRows(rows, choices, wanted), [rows, choices, wanted]);
  const shownConflicts = useMemo(() => shown.filter((r) => r.conflict), [shown]);

  const undo = () => {
    typing.current = false;
    setNote('');
    setHistory((all) => (all.length > 1 ? all.slice(0, -1) : all));
  };
  const choose = (row: Row, text: string) => {
    typing.current = false;
    setFocused(row);
    setNote('');
    list.current?.focus();
    const old = choices.get(row);
    if (old?.hand && old.text === text) return;
    setHistory([...history, new Map(choices).set(row, { text, hand: true })]);
  };

  /** 줄을 옮기고 그 줄이 보이게 굴린다 */
  const go = (to: number) => {
    const at = Math.max(0, Math.min(to, shown.length - 1));
    const row = shown[at];
    const el = list.current;
    if (!row || !el) return;
    typing.current = false;
    byKey.current = true;
    setFocused(row);
    const height = el.clientHeight - el.querySelector('thead')!.clientHeight;
    el.scrollTop = Math.max((at + 1) * HEIGHT - height, Math.min(el.scrollTop, at * HEIGHT));
  };
  /** 옆 칸의 글자를 고른다 */
  const step = (by: 1 | -1) => {
    if (!focused?.conflict || !shown.includes(focused)) return;
    const texts = distinct([focused.original, ...skins.map((s) => valueOf(focused, s))].filter((t) => t !== null));
    const now = texts.indexOf(resultOf(focused, choices));
    const text = now < 0 ? texts.at(by > 0 ? 0 : -1) : texts[now + by];
    if (text === undefined) return;
    byKey.current = true;
    choose(focused, text);
  };

  const onKey = (e: KeyboardEvent) => {
    if (busy || e.isComposing) return;
    const at = e.target;
    const run = (work: () => void) => {
      e.preventDefault();
      work();
    };
    if (e.ctrlKey || e.metaKey) {
      // 한글 입력 상태에서는 key 가 'ㅋ' 처럼 들어오므로 자판의 자리로 본다
      if (e.code === 'KeyF') run(() => find.current?.select());
      else if (e.code === 'Enter') run(build);
      // 글자를 쓰는 칸에서는 그 칸의 되돌리기를 쓴다
      else if (e.code === 'KeyZ' && !e.shiftKey && !(at instanceof HTMLTextAreaElement)) run(undo);
      return;
    }
    if (at instanceof HTMLTextAreaElement) {
      if (e.key === 'Escape') run(() => list.current?.focus());
      return;
    }
    const inList = at === document.body || at instanceof HTMLDialogElement || (at instanceof Node && !!list.current?.contains(at));
    if (!inList && at !== find.current) return;
    const now = focused ? shown.indexOf(focused) : -1;
    const page = Math.max(1, Math.floor((list.current?.clientHeight ?? 0) / HEIGHT) - 2);
    if (e.key === 'ArrowDown') run(() => go(now + 1));
    else if (e.key === 'ArrowUp') run(() => go(now - 1));
    else if (e.key === 'PageDown') run(() => go(now + page));
    else if (e.key === 'PageUp') run(() => go(now - page));
    else if (at === find.current) {
      if (e.key === 'Enter') run(() => {
        list.current?.focus();
        if (now < 0) go(0);
      });
    } else if (e.key === 'ArrowRight') run(() => step(1));
    else if (e.key === 'ArrowLeft') run(() => step(-1));
    else if (e.key === 'Home') run(() => go(0));
    else if (e.key === 'End') run(() => go(shown.length - 1));
    else if (e.key === 'Enter' && focused?.conflict) run(() => document.querySelector<HTMLTextAreaElement>('#typed')?.select());
  };
  const handler = useRef(onKey);
  useEffect(() => {
    handler.current = onKey;
  });
  useEffect(() => {
    const listen = (e: KeyboardEvent) => handler.current(e);
    window.addEventListener('keydown', listen);
    // 열자마자 방향키로 고를 수 있게 한다
    list.current?.focus();
    return () => window.removeEventListener('keydown', listen);
  }, []);
  useEffect(() => {
    if (byKey.current) list.current?.querySelector('.focused [aria-pressed=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    byKey.current = false;
  }, [focused, choices]);

  /** 한 번 쓰기 시작해서 다른 일을 할 때까지를 한 단계로 본다 */
  const type = (row: Row, text: string) => {
    const next = new Map(choices).set(row, { text, hand: true });
    setHistory(typing.current ? [...history.slice(0, -1), next] : [...history, next]);
    typing.current = true;
    setNote('');
  };
  const all = (skin: string) => {
    typing.current = false;
    const { choices: next, changed, kept } = chooseAll(shownConflicts, choices, skin);
    if (changed > 0) setHistory([...history, next]);
    setNote(`${changed}곳을 '${skin}' 스킨 것으로 바꿨습니다.${kept > 0 ? ` 직접 고른 ${kept}곳은 그대로 뒀습니다.` : ''}`);
    list.current?.focus();
  };

  const show = async (on: boolean) => {
    setShowing(on);
    if (!on || settled) return;
    try {
      setSettled(rowsOf(await loadSettled(), false));
    } catch (e) {
      setShowing(false);
      setNote(String(e));
    }
  };

  const close = () => {
    if (history.length > 1) setNote('닫으면 고른 것이 모두 사라집니다. 그래도 닫으려면 취소를 누르세요.');
    else onClose();
  };

  const build = () => onBuild(toPicks(review.fingerprint, choices));

  return (
    <Dialog title={`충돌 ${conflicts.length}곳`} size="full" busy={busy} onClose={close}>
      <p className="muted">
        쓰고 싶은 글자를 누르세요. 그냥 두면 목록에서 더 아래에 있는 스킨의 글자가 들어갑니다. 여기서 고른 것은 이번 모드에만 쓰입니다.
      </p>
      <div className="filters">
        <input ref={find} type="search" className="name" aria-label="찾기" placeholder="찾기" value={filter.query} onChange={(e) => setFilter({ ...filter, query: e.target.value })} />
        <select aria-label="파일" value={filter.file} onChange={(e) => setFilter({ ...filter, file: e.target.value })}>
          <option value="">파일 전체</option>
          {distinct(rows.map((r) => r.file)).map((f) => <option key={f} value={f}>{fileName(f)}</option>)}
        </select>
        <select aria-label="언어" value={filter.lang} onChange={(e) => setFilter({ ...filter, lang: e.target.value })}>
          <option value="">언어 전체</option>
          {distinct(rows.map((r) => r.lang)).map((l) => <option key={l} value={l}>{langName(l)}</option>)}
        </select>
        {pairs.length > 1 && (
          <select
            aria-label="충돌한 스킨"
            value={filter.pair ? pairs.findIndex((p) => p[0] === filter.pair![0] && p[1] === filter.pair![1]) : ''}
            onChange={(e) => setFilter({ ...filter, pair: e.target.value === '' ? null : pairs[Number(e.target.value)]! })}
          >
            <option value="">스킨 전체</option>
            {pairs.map(([a, b], n) => <option key={n} value={n}>{a}, {b}</option>)}
          </select>
        )}
        <label>
          <input type="checkbox" checked={showing} onChange={(e) => void show(e.target.checked)} /> 충돌 없는 것도 보기
        </label>
        {showing && !settled && <span className="muted">불러오는 중…</span>}
      </div>
      <div className="filters">
        <select aria-label="스킨 하나로 통일" value="" disabled={busy || shownConflicts.length === 0} onChange={(e) => all(e.target.value)}>
          <option value="" disabled>스킨 하나로 통일 ({shownConflicts.length}곳)</option>
          {skinsOf(shownConflicts, order).map((s) => <option key={s} value={s}>{s}</option>)}
        </select>
        <button type="button" disabled={busy || history.length === 1} onClick={undo}>되돌리기</button>
        <span role="status">{note}</span>
      </div>

      <Rows key={JSON.stringify([wanted, showing])} list={list} rows={shown} skins={skins} choices={choices} focused={focused} busy={busy} onFocus={(r) => { typing.current = false; setFocused(r); list.current?.focus(); }} onChoose={choose} />

      <Detail row={focused} choices={choices} busy={busy} onType={type} onLeave={() => (typing.current = false)} />

      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions">
        {!progress && <span className="muted">↑↓ 줄 이동 · ←→ 글자 고르기 · Enter 직접 쓰기 · Ctrl+Z 되돌리기 · Ctrl+F 찾기 · Ctrl+Enter 모드 만들기</span>}
        {progress ? (
          <>
            <progress aria-label="모드 만들기 진행" max={progress.total || 1} value={progress.done} />
            <button type="button" onClick={onStop}>중단</button>
          </>
        ) : (
          <>
            <button type="button" onClick={onClose}>취소</button>
            <button type="button" className="primary" onClick={build}>모드 만들기</button>
          </>
        )}
      </div>
    </Dialog>
  );
}

/** 수만 줄이 될 수 있어 화면에 보이는 줄만 그린다 */
function Rows({ list, rows, skins, choices, focused, busy, onFocus, onChoose }: {
  list: RefObject<HTMLDivElement | null>;
  rows: Row[];
  skins: string[];
  choices: Choices;
  focused: Row | null;
  busy: boolean;
  onFocus: (row: Row) => void;
  onChoose: (row: Row, text: string) => void;
}) {
  const [top, setTop] = useState(0);
  const from = Math.max(0, Math.min(Math.floor(top / HEIGHT), rows.length) - 10);
  const seen = rows.slice(from, from + Math.ceil(window.innerHeight / HEIGHT) + 20);
  const after = rows.length - from - seen.length;
  return (
    <div ref={list} className="scroller conflicts" tabIndex={0} role="group" aria-label="충돌 목록" onScroll={(e) => setTop(e.currentTarget.scrollTop)}>
      <table style={{ minWidth: 200 + 160 * (skins.length + 2) }}>
        <thead>
          <tr>
            <th className="c-key">문구</th>
            <th>원본</th>
            {skins.map((s) => <th key={s} title={s}>{s}</th>)}
            <th>들어갈 글자</th>
          </tr>
        </thead>
        <tbody>
          {from > 0 && <tr className="gap" style={{ height: from * HEIGHT }} />}
          {seen.map((r) => {
            const result = resultOf(r, choices);
            const cell = (text: string | null) => {
              if (text === null) return null;
              if (!r.conflict) return <GameText text={text} />;
              return (
                <button type="button" tabIndex={-1} disabled={busy} aria-pressed={text === result} title={text} onClick={(e) => { e.stopPropagation(); onChoose(r, text); }}>
                  <GameText text={text} />
                </button>
              );
            };
            return (
              <tr key={`${r.conflict} ${r.file} ${r.at}`} className={r === focused ? 'focused' : undefined} onClick={() => onFocus(r)}>
                <td title={`${r.key} (${langName(r.lang)}, ${fileName(r.file)})`}>
                  {r.key} <span className="muted">{langName(r.lang)}</span>
                </td>
                <td>{cell(r.original)}</td>
                {skins.map((s) => <td key={s}>{cell(valueOf(r, s))}</td>)}
                <td title={result}><GameText text={result} /></td>
              </tr>
            );
          })}
          {after > 0 && <tr className="gap" style={{ height: after * HEIGHT }} />}
        </tbody>
      </table>
      {rows.length === 0 && <p className="muted none">찾는 글자가 없습니다.</p>}
    </div>
  );
}

/** 고른 줄의 글자 전체를 보고 직접 고쳐 쓴다 */
function Detail({ row, choices, busy, onType, onLeave }: {
  row: Row | null;
  choices: Choices;
  busy: boolean;
  onType: (row: Row, text: string) => void;
  onLeave: () => void;
}) {
  if (!row) return <div className="detail" />;
  const result = resultOf(row, choices);
  return (
    <div className="detail">
      <div>
        <label htmlFor="typed">
          <b>{row.key}</b> <span className="muted">{langName(row.lang)} · {fileName(row.file)}</span>
        </label>
        <textarea id="typed" value={result} readOnly={!row.conflict} disabled={busy} spellCheck={false} onChange={(e) => onType(row, e.target.value)} onBlur={onLeave} />
        {!row.conflict && <span className="muted">충돌이 없는 글자라 보기만 할 수 있습니다.</span>}
        {row.conflict && !sameSlots(row.original ?? row.base, result) && (
          <span className="warn">%d, %0 같은 기호가 원본과 다릅니다. 게임에서 숫자나 이름이 제대로 안 나올 수 있습니다.</span>
        )}
      </div>
      <div>
        <span className="muted">미리보기 (색은 게임과 조금 다를 수 있습니다)</span>
        <div className="preview"><GameText text={result} /></div>
      </div>
    </div>
  );
}
