import { useEffect, useId, useRef, type ReactNode } from 'react';

/** 창 하나. Esc 로 닫히고, `busy` 동안에는 닫히지 않는다 */
export function Dialog({ title, size, busy, onClose, children }: {
  title: string;
  size?: 'wide' | 'full';
  busy?: boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    const el = ref.current!;
    if (!el.open) el.showModal();
    return () => el.close();
  }, []);
  return (
    <dialog
      ref={ref}
      className={size}
      aria-labelledby={id}
      onCancel={(e) => {
        // 이 창 안에서 연 창의 것도 올라온다
        if (e.target !== e.currentTarget) return;
        e.preventDefault();
        if (!busy) onClose();
      }}
    >
      <h2 id={id}>{title}</h2>
      {children}
    </dialog>
  );
}
