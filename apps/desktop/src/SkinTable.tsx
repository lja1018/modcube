import { useEffect, useRef, useState, type CSSProperties, type MouseEvent, type PointerEvent } from 'react';
import type { Skin } from './backend.ts';
import { between, dropIndex, moved } from './order.ts';

export type Action = 'rename' | 'describe' | 'folder' | 'picture' | 'setPicture' | 'overlaps' | 'contents';

const MENU: [Action, string][] = [
  ['contents', '내용'],
  ['rename', '이름 수정'],
  ['describe', '설명 수정'],
  ['setPicture', '예시 이미지 추가'],
  ['folder', '폴더 열기'],
];

/** 이만큼 위아래 끝에 가까우면 끄는 동안 표가 저절로 넘어간다 */
const EDGE = 48;
/** 이만큼 움직여야 끌기로 본다. 그냥 누른 것과 구별한다 */
const SLOP = 4;

export function SkinTable({ skins, onEnable, onMove, onDelete, onAction }: {
  skins: Skin[];
  onEnable: (names: string[], enabled: boolean) => void;
  /** `to` 는 나머지 중 몇 개가 그 위에 오는지 */
  onMove: (names: string[], to: number) => void;
  onDelete: (names: string[]) => void;
  onAction: (action: Action, skin: Skin) => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLTableSectionElement>(null);
  const [selected, setSelected] = useState<ReadonlySet<string>>(new Set());
  /** 순서를 옮기는 중 */
  const [drag, setDrag] = useState<{ names: ReadonlySet<string>; to: number } | null>(null);
  /** 끌어서 선택하는 중. `base` 는 끌기 전부터 선택돼 있던 것 */
  const [sweep, setSweep] = useState<{ from: number; base: ReadonlySet<string> } | null>(null);
  const pointer = useRef(0);
  /** 누르고 아직 움직이지 않았을 때 */
  const pressed = useRef<{ y: number; begin: () => void } | null>(null);
  /** Shift 로 고를 때의 시작 */
  const anchor = useRef('');
  const [menu, setMenu] = useState<{ skins: Skin[]; place: CSSProperties } | null>(null);

  const picked = skins.filter((s) => selected.has(s.name)).map((s) => s.name);
  /** 선택한 줄을 누르면 선택한 것 모두, 아니면 그 줄만 */
  const group = (name: string) => (selected.has(name) ? picked : [name]);

  // 없어진 스킨은 선택에서도 뺀다. 같은 이름으로 다시 추가해도 선택돼 있지 않게 한다
  useEffect(() => {
    const names = new Set(skins.map((s) => s.name));
    setSelected((old) => ([...old].every((n) => names.has(n)) ? old : new Set([...old].filter((n) => names.has(n)))));
  }, [skins]);

  const boxes = () => [...body.current!.rows].map((r) => r.getBoundingClientRect());
  const target = (names: ReadonlySet<string>) =>
    dropIndex(boxes().filter((_, i) => !names.has(skins[i]!.name)).map((b) => b.top + b.height / 2), pointer.current);
  const range = (a: number, b: number) => between(skins, a, b).map((s) => s.name);

  /** 마우스가 있는 높이에 맞춘다. 표가 저절로 넘어갈 때도 부른다 */
  const track = () => {
    if (drag) {
      const to = target(drag.names);
      if (to !== drag.to) setDrag({ ...drag, to });
    }
    if (sweep) {
      const over = Math.min(boxes().filter((b) => b.bottom <= pointer.current).length, skins.length - 1);
      setSelected(new Set([...sweep.base, ...range(sweep.from, over)]));
    }
  };
  const stop = () => {
    pressed.current = null;
    setDrag(null);
    setSweep(null);
  };
  const escape = (e: KeyboardEvent) => {
    if (e.key !== 'Escape' || menu || document.querySelector('dialog[open]')) return;
    if (!drag) setSelected(new Set());
    stop();
  };
  const latest = useRef({ track, escape });
  latest.current = { track, escape };

  const dragging = drag !== null || sweep !== null;
  useEffect(() => {
    if (!dragging) return;
    const timer = setInterval(() => {
      const el = scroller.current!;
      const box = el.getBoundingClientRect();
      const y = pointer.current;
      const by = y < box.top + EDGE ? -10 : y > box.bottom - EDGE ? 10 : 0;
      if (by) {
        el.scrollBy(0, by);
        latest.current.track();
      }
    }, 16);
    return () => clearInterval(timer);
  }, [dragging]);
  useEffect(() => {
    const listen = (e: KeyboardEvent) => latest.current.escape(e);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);

  // HTML5 드래그를 쓰지 않는다: Windows 의 Tauri 에서 파일 끌어다 놓기를 켜면 막힌다
  const start = (e: PointerEvent, index: number) => {
    const at = e.target as Element;
    if (e.button !== 0 || at.closest('button, input')) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    pointer.current = e.clientY;
    const { name } = skins[index]!;
    // ⠿ 가 작아서 순서 칸 전체를 손잡이로 쓴다
    if (at.closest('.c-order')) {
      const names = new Set(group(name));
      pressed.current = { y: e.clientY, begin: () => setDrag({ names, to: target(names) }) };
      return;
    }
    const add = e.ctrlKey || e.metaKey;
    const base = new Set(add ? selected : []);
    const old = skins.findIndex((s) => s.name === anchor.current);
    const from = e.shiftKey && old >= 0 ? old : index;
    if (from === index) anchor.current = name;
    pressed.current = { y: e.clientY, begin: () => setSweep({ from, base }) };
    const next = new Set([...base, ...range(from, index)]);
    if (add && !e.shiftKey && selected.has(name)) next.delete(name);
    setSelected(next);
  };
  const follow = (e: PointerEvent) => {
    pointer.current = e.clientY;
    const press = pressed.current;
    if (press && Math.abs(e.clientY - press.y) > SLOP) {
      pressed.current = null;
      press.begin();
    } else track();
  };
  const drop = () => {
    if (drag) {
      const after = moved(skins, (s) => drag.names.has(s.name), drag.to);
      if (after.some((s, i) => s !== skins[i])) onMove(skins.filter((s) => drag.names.has(s.name)).map((s) => s.name), drag.to);
    }
    stop();
  };

  const rest = drag ? skins.filter((s) => !drag.names.has(s.name)) : [];
  const rowClass = (s: Skin) => {
    const names = [];
    if (!s.enabled) names.push('off');
    if (selected.has(s.name)) names.push('selected');
    if (drag?.names.has(s.name)) names.push('dragged');
    if (drag && s === rest[drag.to]) names.push('drop-above');
    if (drag && drag.to === rest.length && s === rest.at(-1)) names.push('drop-below');
    return names.join(' ') || undefined;
  };

  // 창 밖으로 나가지 않게 끌어올린다
  const menuTop = (y: number, lines: number) => Math.max(8, Math.min(y, window.innerHeight - lines * 34 - 16));
  const rightClick = (e: MouseEvent, s: Skin) => {
    e.preventDefault();
    if (dragging) return;
    const many = selected.has(s.name) && picked.length > 1;
    if (!selected.has(s.name)) {
      setSelected(new Set([s.name]));
      anchor.current = s.name;
    }
    setMenu({
      skins: many ? skins.filter((o) => selected.has(o.name)) : [s],
      place: { left: Math.min(e.clientX, window.innerWidth - 170), top: menuTop(e.clientY, many ? 3 : MENU.length + 1) },
    });
  };
  const menuItems = (): [string, () => void, boolean?][] => {
    const [one] = menu!.skins;
    const names = menu!.skins.map((s) => s.name);
    if (names.length > 1) return [['켜기', () => onEnable(names, true)], ['끄기', () => onEnable(names, false)], [`${names.length}개 삭제`, () => onDelete(names), true]];
    return [
      ...MENU.map(([action, label]): [string, () => void] => [action === 'setPicture' && one!.hasImage ? '예시 이미지 변경' : label, () => onAction(action, one!)]),
      ['삭제', () => onDelete(names), true],
    ];
  };

  return (
    <>
      {picked.length > 0 ? (
        <div className="guide">
          <span role="status">{picked.length}개 선택</span>
          <button type="button" onClick={() => onEnable(picked, true)}>켜기</button>
          <button type="button" onClick={() => onEnable(picked, false)}>끄기</button>
          <button type="button" className="err" onClick={() => onDelete(picked)}>삭제</button>
          <button type="button" className="link" onClick={() => setSelected(new Set())}>선택 해제</button>
        </div>
      ) : (
        <p className="guide">스킨에 지정한 순서대로 적용합니다.</p>
      )}
      <div className="scroller" ref={scroller} onScroll={() => setMenu(null)}>
        <table className={drag ? 'dragging' : undefined}>
          <thead>
            <tr>
              <th className="c-on">사용</th>
              <th className="c-order">순서</th>
              <th className="c-name">이름</th>
              <th>설명</th>
              <th className="c-picture">예시</th>
              <th className="c-state">상태</th>
              <th className="c-menu" aria-label="메뉴" />
            </tr>
          </thead>
          <tbody ref={body}>
            {skins.map((s, i) => (
              <tr
                key={s.name}
                className={rowClass(s)}
                aria-selected={selected.has(s.name)}
                // 글자 선택은 pointerdown 이 아니라 mousedown 에서 막아야 한다
                onMouseDown={(e) => {
                  if (!(e.target as Element).closest('button, input')) e.preventDefault();
                }}
                onPointerDown={(e) => start(e, i)}
                onPointerMove={follow}
                onPointerUp={drop}
                onPointerCancel={stop}
                onContextMenu={(e) => rightClick(e, s)}
                onDoubleClick={(e) => {
                  if (!(e.target as Element).closest('button, input')) onAction('contents', s);
                }}
              >
                <td className="c-on">
                  <input type="checkbox" aria-label={`${s.name} 사용`} checked={s.enabled} onChange={(e) => onEnable(group(s.name), e.target.checked)} />
                </td>
                <td className="c-order">
                  <span className="grip" title="끌어서 순서 변경">
                    ⠿ <b>{i + 1}</b>
                  </span>
                  <button type="button" aria-label={`${s.name} 위로`} disabled={i === 0} onClick={() => onMove([s.name], i - 1)}>
                    ▲
                  </button>
                  <button type="button" aria-label={`${s.name} 아래로`} disabled={i === skins.length - 1} onClick={() => onMove([s.name], i + 1)}>
                    ▼
                  </button>
                </td>
                <td className="c-name" title={s.name}>
                  {s.name}
                </td>
                <td className="muted" title={s.description}>
                  {s.description}
                </td>
                <td className="c-picture">
                  {s.hasImage && (
                    <button type="button" className="link" onClick={() => onAction('picture', s)}>
                      보기
                    </button>
                  )}
                </td>
                <td className="c-state">
                  {s.files === 0 && !s.trimmed && <span className="err">파일 없음</span>}
                  {s.trimmed && (
                    <button type="button" className="link" onClick={() => onAction('contents', s)}>
                      일부 제외
                    </button>
                  )}
                  {s.overlaps.length > 0 && (
                    <button type="button" className="link" onClick={() => onAction('overlaps', s)}>
                      {s.overlaps.length} 충돌
                    </button>
                  )}
                </td>
                <td className="c-menu">
                  <button
                    type="button"
                    aria-label={`${s.name} 메뉴`}
                    aria-haspopup="menu"
                    onClick={(e) => {
                      const box = e.currentTarget.getBoundingClientRect();
                      setMenu({ skins: [s], place: { right: window.innerWidth - box.right, top: menuTop(box.bottom + 4, MENU.length + 1) } });
                    }}
                  >
                    ⋯
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {menu && (
          <div className="menu-back" onClick={() => setMenu(null)} onContextMenu={(e) => { e.preventDefault(); setMenu(null); }} onKeyDown={(e) => e.key === 'Escape' && setMenu(null)}>
            <div className="menu" role="menu" style={menu.place}>
              {menuItems().map(([label, act, bad], n) => (
                <button key={label} type="button" role="menuitem" className={bad ? 'err' : undefined} autoFocus={n === 0} onClick={act}>
                  {label}
                </button>
              ))}
            </div>
          </div>
        )}
      </div>
    </>
  );
}
