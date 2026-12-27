import { useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import type { PartConflict } from './backend.ts';
import { byFolder, imageSkins, nameOf } from './images.ts';
import { BOTH, brief, chooseBoth, chooseParts, colorOf, fieldName, filterParts, keyOf, pickedPart, type PartChoices } from './parts.ts';
import { useRowKeys } from './row-keys.ts';

type Option = PartConflict['options'][number];

const NONE: PartChoices = new Map();
const who = (part: PartConflict, o: Option) =>
  o.kind === 'both' ? (part.options.filter((x) => x.skins.length > 0).length > 2 ? '모두 적용' : '둘 다 적용') : [...(o.kind === 'original' ? ['게임 원본'] : []), ...o.skins].join(', ');
const where = (part: PartConflict) => [...part.item, ...(part.field === null ? [] : [fieldName(part.field)])].join(' › ') || (part.options.some((o) => o.kind === 'file') ? '지형 전체' : '파일 전체');
const canBoth = (parts: PartConflict[]) => parts.some((p) => p.options.some((o) => o.id === BOTH));

function Value({ option }: { option: Option }) {
  const color = colorOf(option.value);
  return <span>{color && <i className="swatch" style={{ background: color }} />}{brief(option)}</span>;
}

/** 화면 배치와 모델 파일에서 스킨끼리 충돌한 곳을 보고, 어느 스킨 것을 쓸지 고른다 */
export function PartConflicts({ parts, order, history, setHistory, active, busy }: {
  parts: PartConflict[];
  /** 켜진 스킨을 목록 순서대로 */
  order: string[];
  /** 고를 때마다 앞의 상태를 쌓아 두고, 되돌리면 하나씩 뺀다. 맨 끝이 지금 고른 것 */
  history: PartChoices[];
  setHistory: Dispatch<SetStateAction<PartChoices[]>>;
  /** 다른 탭을 보는 동안에도 찾던 것과 보던 줄을 잃지 않게 숨겨만 둔다 */
  active: boolean;
  busy: boolean;
}) {
  const fresh = useMemo(() => parts.filter((p) => !p.saved).length, [parts]);
  /** 전에 해결한 충돌과 새 충돌이 섞여 있다 */
  const mixed = fresh > 0 && fresh < parts.length;
  const [query, setQuery] = useState('');
  const [onlyFresh, setOnlyFresh] = useState(mixed);
  const [note, setNote] = useState('');
  const choices = history.at(-1)!;
  const folders = useMemo(() => byFolder(filterParts(parts, query, onlyFresh)), [parts, query, onlyFresh]);
  const shown = useMemo(() => folders.flatMap((f) => f.images), [folders]);
  const [focused, setFocused] = useState<PartConflict | null>(shown[0] ?? null);
  const list = useRef<HTMLDivElement>(null);
  const find = useRef<HTMLInputElement>(null);

  const choose = (part: PartConflict, id: string) => {
    setFocused(part);
    setNote('');
    list.current?.focus();
    const old = choices.get(keyOf(part));
    if (old?.hand && old.id === id) return;
    setHistory([...history, new Map(choices).set(keyOf(part), { id, hand: true })]);
  };
  const apply = ({ choices: next, matched, kept }: ReturnType<typeof chooseParts>, what: string) => {
    if ([...next].some(([k, c]) => choices.get(k)?.id !== c.id)) setHistory([...history, next]);
    setNote(`${matched}개를 ${what} 변경했습니다.${kept > 0 ? ` 직접 선택한 ${kept}개는 유지했습니다.` : ''}`);
    list.current?.focus();
  };
  const all = (some: PartConflict[], skin: string) => apply(chooseParts(some, choices, skin), `'${skin}' 스킨으로`);
  const both = (some: PartConflict[]) => apply(chooseBoth(some, choices), '모두 적용으로');
  const undo = () => {
    setNote('');
    setHistory((all) => (all.length > 1 ? all.slice(0, -1) : all));
  };
  const reset = () => {
    setHistory([...history, NONE]);
    setNote('초기화했습니다.');
    list.current?.focus();
  };
  const step = (by: 1 | -1) => {
    if (!focused || !shown.includes(focused)) return;
    const next = focused.options[focused.options.findIndex((o) => o.id === pickedPart(focused, choices)) + by];
    if (next) choose(focused, next.id);
  };
  useRowKeys({ active, busy, list, find, shown, focused, setFocused, step, undo });

  return (
    <div className="tab" hidden={!active}>
      {mixed && <p><b>새 충돌 {fresh}개를 선택해 주세요.</b> 나머지 {parts.length - fresh}개는 이전 선택을 유지합니다.</p>}
      <p className="muted">
        선택하지 않으면 아래쪽 스킨으로 적용합니다.
      </p>
      <div className="filters">
        <input ref={find} type="search" className="name" aria-label="찾기" placeholder="찾기" value={query} onChange={(e) => setQuery(e.target.value)} />
        {mixed && <label><input type="checkbox" checked={onlyFresh} onChange={(e) => setOnlyFresh(e.target.checked)} /> 새 충돌만</label>}
        <select aria-label="일괄 선택" value="" disabled={busy || shown.length === 0} onChange={(e) => all(shown, e.target.value)}>
          <option value="" disabled>일괄 선택 ({shown.length})</option>
          {imageSkins(shown, order).map((s) => <option key={s} value={s}>{s}</option>)}
        </select>
        <button type="button" disabled={busy || history.length === 1} onClick={undo}>되돌리기</button>
        <button type="button" disabled={busy || choices.size === 0} onClick={reset}>초기화</button>
        <span role="status">{note}</span>
      </div>

      <div ref={list} className="scroller conflicts images parts" tabIndex={0} role="group" aria-label="충돌한 배치와 모델 목록">
        {folders.map(({ folder, images: some }) => (
          <section key={folder}>
            <h3 title={folder}>
              {folder} <span className="muted">{some.length}개 일괄 선택</span>
              {imageSkins(some, order).map((s) => <button key={s} type="button" title={s} disabled={busy} onClick={() => all(some, s)}>{s}</button>)}
              {canBoth(some) && <button type="button" disabled={busy} onClick={() => both(some)}>모두 적용</button>}
            </h3>
            {some.map((p) => (
              <div key={keyOf(p)} className={`image-row${p === focused ? ' focused' : ''}`} onClick={() => { setFocused(p); list.current?.focus(); }}>
                <div className="file" title={p.file}>
                  {mixed && !p.saved && <span className="fresh">새 충돌</span>}{where(p)}
                  <br />
                  <small>{nameOf(p.file)}</small>
                </div>
                <div className="image-options">
                  {p.options.map((o) => (
                    <button key={o.id} type="button" className="option" tabIndex={-1} disabled={busy} aria-pressed={o.id === pickedPart(p, choices)} title={`${who(p, o)}\n${brief(o)}`} onClick={(e) => { e.stopPropagation(); choose(p, o.id); }}>
                      <small>{who(p, o)}</small>
                      <Value option={o} />
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </section>
        ))}
        {shown.length === 0 && <p className="muted none">검색 결과 없음</p>}
      </div>

      <div className="values" role="group" aria-label="전체 내용">
        {focused?.options.filter((o) => o.kind !== 'both').map((o) => (
          <div key={o.id} className={o.id === pickedPart(focused, choices) || pickedPart(focused, choices) === BOTH ? 'picked' : undefined}>
            <small>{who(focused, o)}</small>
            <pre>{o.value ?? brief(o)}</pre>
          </div>
        ))}
      </div>
    </div>
  );
}
