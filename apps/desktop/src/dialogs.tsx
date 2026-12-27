import { useEffect, useState } from 'react';
import type { Skin } from './backend.ts';
import { Dialog } from './Dialog.tsx';

/** 이름·설명 고치기. 저장에 실패하면 이유를 보여 주고 창을 남긴다 */
export function TextDialog({ title, label, value, onSave, onClose }: {
  title: string;
  label: string;
  value: string;
  onSave: (text: string) => Promise<void>;
  onClose: () => void;
}) {
  const [text, setText] = useState(value);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  return (
    <Dialog title={title} busy={busy} onClose={onClose}>
      <form
        onSubmit={async (e) => {
          e.preventDefault();
          setBusy(true);
          try {
            await onSave(text);
            onClose();
          } catch (err) {
            setError(String(err));
            setBusy(false);
          }
        }}
      >
        <input className="name" aria-label={label} autoFocus value={text} onChange={(e) => setText(e.target.value)} />
        {error && <p className="err" role="alert">{error}</p>}
        <div className="actions">
          <button type="button" disabled={busy} onClick={onClose}>
            취소
          </button>
          <button className="primary" disabled={busy}>
            저장
          </button>
        </div>
      </form>
    </Dialog>
  );
}

export function DeleteDialog({ names, onDelete, onClose }: { names: string[]; onDelete: () => void; onClose: () => void }) {
  return (
    <Dialog title="스킨 삭제" onClose={onClose}>
      <p>
        {names.length === 1 ? <><b>{names[0]}</b> 스킨을</> : `스킨 ${names.length}개를`} 삭제할까요? 휴지통에서 복구할 수 있습니다.
      </p>
      {names.length > 1 && <ul className="overlaps">{names.map((n) => <li key={n}>{n}</li>)}</ul>}
      <div className="actions">
        <button type="button" autoFocus onClick={onClose}>
          취소
        </button>
        <button type="button" className="danger" onClick={onDelete}>
          삭제
        </button>
      </div>
    </Dialog>
  );
}

export function OverlapDialog({ skin, onClose }: { skin: Skin; onClose: () => void }) {
  return (
    <Dialog title="겹치는 스킨" onClose={onClose}>
      <p>
        <b>{skin.name}</b> 스킨과 같은 파일을 바꾸는 스킨입니다. 아래쪽 스킨이 우선합니다.
      </p>
      <ul className="overlaps">
        {skin.overlaps.map((o) => (
          <li key={o.name}>
            <span>{o.name}</span>
            <span className="muted">파일 {o.files}개</span>
          </li>
        ))}
      </ul>
      <div className="actions">
        <button type="button" autoFocus onClick={onClose}>
          닫기
        </button>
      </div>
    </Dialog>
  );
}

export function PictureDialog({ name, load, onChange, onClose }: {
  name: string;
  load: () => Promise<Blob>;
  /** 새 그림을 고른다. 바꿨으면 true */
  onChange: () => Promise<boolean>;
  onClose: () => void;
}) {
  const [url, setUrl] = useState('');
  const [error, setError] = useState('');
  const [version, setVersion] = useState(0);
  useEffect(() => {
    let made = '';
    let gone = false;
    load().then(
      (blob) => {
        if (gone) return;
        made = URL.createObjectURL(blob);
        setError('');
        setUrl(made);
      },
      (e) => !gone && setError(String(e)),
    );
    return () => {
      gone = true;
      if (made) URL.revokeObjectURL(made);
    };
    // load 는 그릴 때마다 새로 만들어지므로 이름과 바꾼 횟수만 본다
  }, [name, version]);
  return (
    <Dialog title={name} size="wide" onClose={onClose}>
      {error ? (
        <p className="err" role="alert">{error}</p>
      ) : (
        url && <img src={url} alt={`${name} 예시`} onError={() => setError('그림을 열 수 없습니다')} />
      )}
      <div className="actions">
        <button
          type="button"
          onClick={async () => {
            if (await onChange()) setVersion((v) => v + 1);
          }}
        >
          변경
        </button>
        <button type="button" className="primary" autoFocus onClick={onClose}>
          닫기
        </button>
      </div>
    </Dialog>
  );
}
