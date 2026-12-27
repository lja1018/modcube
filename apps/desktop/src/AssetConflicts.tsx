import { useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import type { AssetConflict, Backend } from './backend.ts';
import { chooseImages, imageSkins, pickedOf, type ImageChoices } from './images.ts';
import { FontSample, usePlayer } from './preview.tsx';
import { useRowKeys } from './row-keys.ts';
import { runeName } from './runes.ts';

const NONE: ImageChoices = new Map();
/** 직접 지정한 것도 스킨 하나처럼 이름을 붙여 고른다 */
const CUSTOM = '직접 지정한 것';

/** 충돌한 룬 소리와 글꼴을 들어 보거나 보고, 어느 것을 쓸지 고른다 */
export function AssetConflicts({ assets: raw, order, history, setHistory, active, busy, backend }: {
  assets: AssetConflict[];
  /** 켜진 스킨을 목록 순서대로 */
  order: string[];
  /** 고를 때마다 앞의 상태를 쌓아 두고, 되돌리면 하나씩 뺀다. 맨 끝이 지금 고른 것 */
  history: ImageChoices[];
  setHistory: Dispatch<SetStateAction<ImageChoices[]>>;
  active: boolean;
  busy: boolean;
  backend: Backend;
}) {
  const assets = useMemo(() => raw.map((a) => ({ ...a, options: a.options.map((o) => ({ id: o.id, skins: o.custom ? [...o.skins, CUSTOM] : o.skins })) })), [raw]);
  type Asset = (typeof assets)[number];
  const fresh = useMemo(() => assets.filter((a) => !a.saved).length, [assets]);
  /** 전에 해결한 충돌과 새 충돌이 섞여 있다 */
  const mixed = fresh > 0 && fresh < assets.length;
  const [note, setNote] = useState('');
  const choices = history.at(-1)!;
  const groups = useMemo(
    () => [
      { name: '룬 소리', rows: assets.filter((a) => a.rune !== null) },
      { name: '글꼴', rows: assets.filter((a) => a.rune === null) },
    ].filter((g) => g.rows.length > 0),
    [assets],
  );
  const shown = useMemo(() => groups.flatMap((g) => g.rows), [groups]);
  const [focused, setFocused] = useState<Asset | null>(shown[0] ?? null);
  const list = useRef<HTMLDivElement>(null);
  const find = useRef<HTMLInputElement>(null);
  const { playing, play } = usePlayer(setNote);

  const choose = (asset: Asset, id: string) => {
    setFocused(asset);
    setNote('');
    list.current?.focus();
    const old = choices.get(asset.file);
    if (old?.hand && old.id === id) return;
    setHistory([...history, new Map(choices).set(asset.file, { id, hand: true })]);
  };
  const all = (some: Asset[], skin: string) => {
    const { choices: next, matched, kept } = chooseImages(some, choices, skin);
    if ([...next].some(([f, c]) => choices.get(f)?.id !== c.id)) setHistory([...history, next]);
    setNote(`${matched}개를 '${skin}'${skin === CUSTOM ? '으로' : ' 스킨 것으로'} 바꿨습니다.${kept > 0 ? ` 하나씩 고른 ${kept}개는 그대로입니다.` : ''}`);
    list.current?.focus();
  };
  const undo = () => {
    setNote('');
    setHistory((all) => (all.length > 1 ? all.slice(0, -1) : all));
  };
  const reset = () => {
    setHistory([...history, NONE]);
    setNote('모두 처음으로 돌렸습니다.');
    list.current?.focus();
  };
  const step = (by: 1 | -1) => {
    const next = focused?.options[focused.options.findIndex((o) => o.id === pickedOf(focused, choices)) + by];
    if (next) choose(focused!, next.id);
  };
  useRowKeys({ active, busy, list, find, shown, focused, setFocused, step, undo });

  return (
    <div className="tab" hidden={!active}>
      {mixed && <p><b>새 충돌 {fresh}개를 골라 주세요.</b> 나머지 {assets.length - fresh}개는 전에 고른 대로 두었습니다.</p>}
      <p className="muted">
        어느 것을 쓸지 고르세요. 고르지 않으면 직접 지정한 것을 쓰고, 그것도 없으면 아래쪽 스킨 것을 씁니다.
      </p>
      <div className="filters">
        <button type="button" disabled={busy || history.length === 1} onClick={undo}>되돌리기</button>
        <button type="button" disabled={busy || choices.size === 0} onClick={reset}>모두 처음으로</button>
        <span role="status">{note}</span>
      </div>
      <div ref={list} className="scroller conflicts images assets" tabIndex={0} role="group" aria-label="충돌한 룬 소리와 글꼴 목록">
        {groups.map(({ name, rows }) => (
          <section key={name}>
            <h3>
              {name} <span className="muted">{rows.length}개 한꺼번에 고르기</span>
              {imageSkins(rows, order).map((s) => <button key={s} type="button" title={s} disabled={busy} onClick={() => all(rows, s)}>{s}</button>)}
            </h3>
            {rows.map((a) => (
              <div key={a.file} className={`image-row${a === focused ? ' focused' : ''}`} onClick={() => { setFocused(a); list.current?.focus(); }}>
                <div className="file">{mixed && !a.saved && <span className="fresh">새 충돌</span>}{a.rune === null ? a.file : runeName(a.rune)}</div>
                <div className="image-options">
                  {a.options.map((o) => {
                    const [who, key] = [o.skins.join(', '), `${a.file}\n${o.id}`];
                    return (
                      <div key={o.id} className="asset">
                        <button type="button" className="option" tabIndex={-1} disabled={busy} aria-pressed={o.id === pickedOf(a, choices)} title={who} onClick={(e) => { e.stopPropagation(); choose(a, o.id); }}>
                          {a.rune === null && <FontSample id={o.id} load={() => backend.assetFont(a.file, o.id)} />}
                          <small>{who}</small>
                        </button>
                        {a.rune !== null && (
                          <button type="button" tabIndex={-1} aria-label={`${who} ${playing === key ? '멈추기' : '듣기'}`} onClick={(e) => { e.stopPropagation(); setFocused(a); setNote(''); void play(key, () => backend.assetSound(a.file, o.id)); }}>
                            {playing === key ? '멈추기' : '듣기'}
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            ))}
          </section>
        ))}
      </div>
    </div>
  );
}
