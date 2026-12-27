import { useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import type { PartConflict } from './backend.ts';
import { byFolder, imageSkins, nameOf } from './images.ts';
import { BOTH, brief, chooseBoth, chooseParts, colorOf, fieldName, filterParts, keyOf, pickedPart, type PartChoices } from './parts.ts';
import { useRowKeys } from './row-keys.ts';

type Option = PartConflict['options'][number];

const NONE: PartChoices = new Map();
const who = (part: PartConflict, o: Option) =>
  o.kind === 'both' ? (part.options.filter((x) => x.skins.length > 0).length > 2 ? '모두 넣기' : '둘 다 넣기') : [...(o.kind === 'original' ? ['게임 원본'] : []), ...o.skins].join(', ');
const where = (part: PartConflict) => [...part.item, ...(part.field === null ? [] : [fieldName(part.field)])].join(' › ') || '파일 전체';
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
    setNote(`${matched}곳을 ${what} 골랐습니다.${kept > 0 ? ` 직접 고른 ${kept}곳은 그대로 뒀습니다.` : ''}`);
    list.current?.focus();
  };
  const all = (some: PartConflict[], skin: string) => apply(chooseParts(some, choices, skin), `'${skin}' 스킨 것으로`);
  const both = (some: PartConflict[]) => apply(chooseBoth(some, choices), '모두 넣는 것으로');
  const undo = () => {
    setNote('');
    setHistory((all) => (all.length > 1 ? all.slice(0, -1) : all));
  };
  const reset = () => {
    setHistory([...history, NONE]);
    setNote('고른 것을 모두 지웠습니다. 되돌리기를 누르면 다시 돌아옵니다.');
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
      {mixed && <p><b>새 충돌 {fresh}곳을 확인해 주세요.</b> 전에 해결한 충돌 {parts.length - fresh}곳은 그대로 채워 두었습니다.</p>}
      <p className="muted">
        여러 스킨이 화면 배치나 모델의 같은 곳을 다르게 바꿨습니다. 어느 스킨 것을 쓸지 고르세요. 고르지 않으면 목록에서 더 아래에 있는 스킨 것을 씁니다. 고른 것은 모드를 만들 때 저장되어 다음에도 그대로 씁니다.
      </p>
      <div className="filters">
        <input ref={find} type="search" className="name" aria-label="찾기" placeholder="파일이나 스킨 이름 찾기" value={query} onChange={(e) => setQuery(e.target.value)} />
        {mixed && <label><input type="checkbox" checked={onlyFresh} onChange={(e) => setOnlyFresh(e.target.checked)} /> 새 충돌만 보기</label>}
        <select aria-label="스킨 하나로 통일" value="" disabled={busy || shown.length === 0} onChange={(e) => all(shown, e.target.value)}>
          <option value="" disabled>스킨 하나로 통일 ({shown.length}곳)</option>
          {imageSkins(shown, order).map((s) => <option key={s} value={s}>{s}</option>)}
        </select>
        <button type="button" disabled={busy || history.length === 1} onClick={undo}>되돌리기</button>
        <button type="button" disabled={busy || choices.size === 0} onClick={reset}>모두 처음으로</button>
        <span role="status">{note}</span>
      </div>

      <div ref={list} className="scroller conflicts images parts" tabIndex={0} role="group" aria-label="충돌한 배치와 모델 목록">
        {folders.map(({ folder, images: some }) => (
          <section key={folder}>
            <h3 title={folder}>
              {folder} <span className="muted">충돌 {some.length}곳 · 모두 이 스킨 것으로</span>
              {imageSkins(some, order).map((s) => <button key={s} type="button" title={s} disabled={busy} onClick={() => all(some, s)}>{s}</button>)}
              {canBoth(some) && <button type="button" disabled={busy} onClick={() => both(some)}>모두 넣기</button>}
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
        {shown.length === 0 && <p className="muted none">찾는 것이 없습니다.</p>}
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
