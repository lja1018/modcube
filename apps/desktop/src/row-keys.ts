import { useEffect, useRef, type RefObject } from 'react';

/** 충돌 목록을 자판으로 다룬다. ↑↓ 줄 이동, ←→ 고르기, Ctrl+Z 되돌리기, Ctrl+F 찾기 */
export function useRowKeys<T>({ active, busy, list, find, shown, focused, setFocused, step, undo }: {
  active: boolean;
  busy: boolean;
  list: RefObject<HTMLDivElement | null>;
  find: RefObject<HTMLInputElement | null>;
  shown: T[];
  focused: T | null;
  setFocused: (row: T) => void;
  step: (by: 1 | -1) => void;
  undo: () => void;
}) {
  const byKey = useRef(false);
  const go = (to: number) => {
    const row = shown[Math.max(0, Math.min(to, shown.length - 1))];
    if (!row) return;
    byKey.current = true;
    setFocused(row);
  };

  const onKey = (e: KeyboardEvent) => {
    if (!active || busy || e.isComposing) return;
    const at = e.target;
    const run = (work: () => void) => {
      e.preventDefault();
      work();
    };
    if (e.ctrlKey || e.metaKey) {
      // 한글 입력 상태에서는 key 가 'ㅋ' 처럼 들어오므로 자판의 자리로 본다
      if (e.code === 'KeyF') run(() => find.current?.select());
      else if (e.code === 'KeyZ' && !e.shiftKey) run(undo);
      return;
    }
    const inList = at === document.body || at instanceof HTMLDialogElement || (at instanceof Node && !!list.current?.contains(at));
    if (!inList && at !== find.current) return;
    const now = focused ? shown.indexOf(focused) : -1;
    if (e.key === 'ArrowDown') run(() => go(now + 1));
    else if (e.key === 'ArrowUp') run(() => go(now - 1));
    else if (at === find.current) {
      if (e.key === 'Enter') run(() => {
        list.current?.focus();
        if (now < 0) go(0);
      });
    } else if (e.key === 'ArrowRight') run(() => step(1));
    else if (e.key === 'ArrowLeft') run(() => step(-1));
    else if (e.key === 'Home') run(() => go(0));
    else if (e.key === 'End') run(() => go(shown.length - 1));
  };
  const handler = useRef(onKey);
  useEffect(() => {
    handler.current = onKey;
  });
  useEffect(() => {
    const listen = (e: KeyboardEvent) => handler.current(e);
    window.addEventListener('keydown', listen);
    return () => window.removeEventListener('keydown', listen);
  }, []);
  // 열자마자 방향키로 고를 수 있게 한다
  useEffect(() => {
    if (active) list.current?.focus();
  }, [active, list]);
  useEffect(() => {
    if (byKey.current) list.current?.querySelector('.focused')?.scrollIntoView({ block: 'nearest' });
    byKey.current = false;
  }, [focused, list]);
}
