import { useEffect, useRef, useState, type PointerEvent } from 'react';
import type { Skin } from './backend.ts';
import { dropIndex } from './order.ts';

export type Action = 'rename' | 'describe' | 'folder' | 'delete' | 'picture' | 'setPicture' | 'overlaps' | 'contents';

const MENU: [Action, string][] = [
  ['contents', '내용'],
  ['rename', '이름 수정'],
  ['describe', '설명 수정'],
  ['setPicture', '예시 그림 추가'],
  ['folder', '폴더 열기'],
  ['delete', '삭제'],
];

/** 이만큼 위아래 끝에 가까우면 끄는 동안 표가 저절로 넘어간다 */
const EDGE = 48;
/** 이만큼 움직여야 끌기로 본다. 그냥 누른 것과 구별한다 */
const SLOP = 4;

export function SkinTable({ skins, onEnable, onMove, onAction }: {
  skins: Skin[];
  onEnable: (name: string, enabled: boolean) => void;
  onMove: (name: string, to: number) => void;
  onAction: (action: Action, skin: Skin) => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLTableSectionElement>(null);
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);
  const pointer = useRef(0);
  const pressed = useRef<{ index: number; y: number } | null>(null);
  const [menu, setMenu] = useState<{ skin: Skin; right: number; top: number } | null>(null);

  const target = (from: number) => {
    const middles = [...body.current!.rows].map((r) => {
      const box = r.getBoundingClientRect();
      return box.top + box.height / 2;
    });
    return dropIndex(middles, from, pointer.current);
  };

  const dragging = drag !== null;
  const from = drag?.from ?? 0;
  useEffect(() => {
    if (!dragging) return;
    const timer = setInterval(() => {
      const el = scroller.current!;
      const box = el.getBoundingClientRect();
      const y = pointer.current;
      const by = y < box.top + EDGE ? -10 : y > box.bottom - EDGE ? 10 : 0;
      if (by) {
        el.scrollBy(0, by);
        setDrag((d) => d && { from, to: target(from) });
      }
    }, 16);
    const cancel = (e: KeyboardEvent) => e.key === 'Escape' && setDrag(null);
    window.addEventListener('keydown', cancel);
    return () => {
      clearInterval(timer);
      window.removeEventListener('keydown', cancel);
    };
  }, [dragging, from]);

  // HTML5 드래그를 쓰지 않는다: Windows 의 Tauri 에서 파일 끌어다 놓기를 켜면 막힌다
  const start = (e: PointerEvent, index: number) => {
    if (e.button !== 0 || (e.target as Element).closest('button, input')) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    pressed.current = { index, y: e.clientY };
  };
  const follow = (e: PointerEvent) => {
    pointer.current = e.clientY;
    const press = pressed.current;
    if (press && Math.abs(e.clientY - press.y) > SLOP) {
      pressed.current = null;
      setDrag({ from: press.index, to: target(press.index) });
      return;
    }
    if (!drag) return;
    const to = target(drag.from);
    if (to !== drag.to) setDrag({ ...drag, to });
  };
  const stop = () => {
    pressed.current = null;
    setDrag(null);
  };
  const drop = () => {
    if (drag && drag.to !== drag.from) onMove(skins[drag.from]!.name, drag.to);
    stop();
  };

  const rowClass = (i: number) => {
    const names = [skins[i]!.enabled ? '' : 'off'];
    if (drag?.from === i) names.push('dragged');
    if (drag && drag.to === i && drag.to !== drag.from) names.push(drag.to < drag.from ? 'drop-above' : 'drop-below');
    return names.join(' ').trim() || undefined;
  };

  return (
    <div className="scroller" ref={scroller} onScroll={() => setMenu(null)}>
      <table className={dragging ? 'dragging' : undefined}>
        <thead>
          <tr>
            <th className="c-on">적용</th>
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
              className={rowClass(i)}
              // 글자 선택은 pointerdown 이 아니라 mousedown 에서 막아야 한다
              onMouseDown={(e) => {
                if (!(e.target as Element).closest('button, input')) e.preventDefault();
              }}
              onPointerDown={(e) => start(e, i)}
              onPointerMove={follow}
              onPointerUp={drop}
              onPointerCancel={stop}
            >
              <td className="c-on">
                <input type="checkbox" aria-label={`${s.name} 적용`} checked={s.enabled} onChange={(e) => onEnable(s.name, e.target.checked)} />
              </td>
              <td className="c-order">
                <span className="grip" title="끌어서 순서 변경">
                  ⠿ <b>{i + 1}</b>
                </span>
                <button type="button" aria-label={`${s.name} 위로`} disabled={i === 0} onClick={() => onMove(s.name, i - 1)}>
                  ▲
                </button>
                <button type="button" aria-label={`${s.name} 아래로`} disabled={i === skins.length - 1} onClick={() => onMove(s.name, i + 1)}>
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
                    {s.overlaps.length}개와 겹침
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
                    // 아래쪽 행에서는 메뉴가 창 밖으로 나가지 않게 끌어올린다
                    const top = Math.min(box.bottom + 4, window.innerHeight - MENU.length * 34 - 16);
                    setMenu({ skin: s, right: window.innerWidth - box.right, top });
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
        <div className="menu-back" onClick={() => setMenu(null)} onKeyDown={(e) => e.key === 'Escape' && setMenu(null)}>
          <div className="menu" role="menu" style={{ right: menu.right, top: menu.top }}>
            {MENU.map(([action, label], n) => (
              <button key={action} type="button" role="menuitem" autoFocus={n === 0} onClick={() => onAction(action, menu.skin)}>
                {action === 'setPicture' && menu.skin.hasImage ? '예시 그림 변경' : label}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
}
