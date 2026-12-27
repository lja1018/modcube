import { useState } from 'react';
import type { Choice, Inspection } from './backend.ts';
import { Dialog } from './Dialog.tsx';
import { nameKey, problems, startRows, toChoices, type Problem, type Row } from './import-plan.ts';
import { resolve } from './place-plan.ts';
import { isPlaced, Places } from './Places.tsx';

const PROBLEM: Record<Problem, string> = {
  empty: '이름을 입력해 주세요',
  twice: '이름이 겹칩니다. 다르게 적어 주세요',
  exists: '이미 있는 이름입니다. 이름을 바꾸거나 아래를 체크해 주세요',
};

export function ImportDialog({ inspection, existing, onImport, onCancel }: {
  inspection: Inspection;
  existing: string[];
  /** 실패하면 던진다. 창은 그대로 남아 고쳐서 다시 할 수 있다 */
  onImport: (choices: Choice[]) => Promise<void>;
  onCancel: () => void;
}) {
  const { source, candidates, skipped, stray } = inspection;
  const [rows, setRows] = useState(() => startRows(inspection));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');

  const have = new Set(existing.map(nameKey));
  const found = problems(rows, existing);
  const picked = rows.filter((r) => r.picked).length;
  const same = rows.filter((r) => r.picked && have.has(nameKey(r.name))).length;
  const placed = candidates.map((c, i) => resolve(c.loose, rows[i]!.placing));
  const waiting = rows.some((r, i) => r.picked && !isPlaced(placed[i]!));
  const many = candidates.length > 1;
  const lost = skipped.reduce((n, s) => n + s.files, 0);

  const edit = (index: number, change: Partial<Row>) => setRows(rows.map((r, i) => (i === index ? { ...r, ...change } : r)));

  const submit = async () => {
    setBusy(true);
    setError('');
    try {
      await onImport(toChoices(rows, existing, candidates));
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  };

  return (
    <Dialog title="스킨 추가" size="wide" busy={busy} onClose={onCancel}>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <p className="muted">
          {source}
          {many && ' 에 스킨이 여러 개 있습니다. 추가할 것을 골라 주세요.'}
        </p>
        {many && (
          <div className="bar">
            <label>
              <input
                type="checkbox"
                checked={picked === rows.length}
                onChange={(e) => setRows(rows.map((r) => ({ ...r, picked: e.target.checked })))}
              />{' '}
              전체 선택
            </label>
            {same > 0 && (
              <>
                <span className="warn">이미 있는 이름 {same}개</span>
                <button type="button" onClick={() => setRows(rows.map((r) => (have.has(nameKey(r.name)) ? { ...r, replace: true } : r)))}>
                  새것으로 바꾸기
                </button>
                <button type="button" onClick={() => setRows(rows.map((r) => (have.has(nameKey(r.name)) ? { ...r, picked: false } : r)))}>
                  빼고 추가하기
                </button>
              </>
            )}
          </div>
        )}
        <ul className="candidates">
          {candidates.map((c, i) => {
            const r = rows[i]!;
            const problem = found[i];
            return (
              <li key={i} className={r.picked ? undefined : 'off'}>
                {many && (
                  <input type="checkbox" aria-label={`${c.name} 고르기`} checked={r.picked} onChange={(e) => edit(i, { picked: e.target.checked })} />
                )}
                <div>
                  <input
                    className="name"
                    aria-label="스킨 이름"
                    aria-invalid={!!problem}
                    value={r.name}
                    disabled={!r.picked}
                    onChange={(e) => edit(i, { name: e.target.value, replace: false })}
                  />
                  <small className="muted">
                    {[c.location, `파일 ${c.files}개`, c.description].filter(Boolean).join(' · ')}
                  </small>
                  {problem && <small className="err">{PROBLEM[problem]}</small>}
                  {r.picked && have.has(nameKey(r.name)) && (
                    <label className="replace">
                      <input type="checkbox" checked={r.replace} onChange={(e) => edit(i, { replace: e.target.checked })} /> 기존 스킨을
                      휴지통에 버리고 바꾸기
                    </label>
                  )}
                </div>
              </li>
            );
          })}
        </ul>
        {candidates.map(
          (c, i) =>
            c.loose.length > 0 &&
            rows[i]!.picked && <Places key={i} loose={c.loose} placing={rows[i]!.placing} resolved={placed[i]!} onChange={(placing) => edit(i, { placing })} />,
        )}
        {stray > 0 && <p className="warn">스킨 폴더 밖에 있는 파일 {stray}개는 뺍니다.</p>}
        {skipped.length > 0 && (
          <details className="skipped">
            <summary className="warn">꺼내지 못한 파일 {lost}개는 뺍니다. 목록 보기</summary>
            <ul>
              {skipped.map((s) => (
                <li key={s.name}>
                  {s.name} <span className="muted">{s.reason}</span>
                </li>
              ))}
            </ul>
          </details>
        )}
        {error && <p className="err" role="alert">{error}</p>}
        <div className="actions">
          <span className="muted">목록 맨 아래에 켜진 채로 추가됩니다</span>
          <button type="button" disabled={busy} onClick={onCancel}>
            취소
          </button>
          <button className="primary" disabled={busy || picked === 0 || waiting || found.some(Boolean)}>
            {busy ? '추가하는 중…' : many ? `${picked}개 추가` : '추가'}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
