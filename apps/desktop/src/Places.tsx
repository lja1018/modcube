import { useState } from 'react';
import type { Loose } from './backend.ts';
import { sortOut, type Placing, type Resolved } from './place-plan.ts';

/** 폴더 없이 파일만 든 스킨에서 파일마다 들어갈 자리를 정하는 부분 */
export function Places({ loose, placing, resolved, onChange }: {
  loose: Loose[];
  placing: Placing;
  resolved: Resolved;
  onChange: (placing: Placing) => void;
}) {
  const [all, setAll] = useState('');
  const { sure, groups, unknown } = sortOut(loose);
  const { places, clashes, wrong } = resolved;
  const { picks, typed, keeps } = placing;
  const out = unknown.filter((i) => !typed[i]?.trim()).length;
  const names = (files: number[]) => (
    <ul>
      {files.map((i) => (
        <li key={i}>{loose[i]!.name}</li>
      ))}
    </ul>
  );

  return (
    <div className="places">
      {sure.length > 0 && (
        <details>
          <summary>폴더를 찾은 파일 {sure.length}개</summary>
          <ul>
            {sure.map((i) => (
              <li key={i}>
                {loose[i]!.name} <span className="muted">→ {loose[i]!.folders[0]}</span>
              </li>
            ))}
          </ul>
        </details>
      )}

      {groups.length > 0 && (
        <section>
          <h3>폴더 선택</h3>
          {groups.map(({ key, folders, files }) => {
            const pick = picks[key];
            const title = files.length === 1 ? loose[files[0]!]!.name : `${loose[files[0]!]!.name} 등 파일 ${files.length}개`;
            return (
              <div key={key} className="choose">
                {files.length === 1 ? (
                  <span>{title}</span>
                ) : (
                  <details>
                    <summary>{title}</summary>
                    {names(files)}
                  </details>
                )}
                <select
                  aria-label={`${title} 추가할 폴더`}
                  value={pick === undefined ? '' : pick === null ? 'out' : `in:${pick}`}
                  onChange={(e) => onChange({ ...placing, picks: { ...picks, [key]: e.target.value === 'out' ? null : e.target.value.slice(3) } })}
                >
                  <option value="" disabled>
                    폴더 선택
                  </option>
                  {folders.map((f) => (
                    <option key={f} value={`in:${f}`}>
                      {f}
                    </option>
                  ))}
                  <option value="out">제외</option>
                </select>
              </div>
            );
          })}
        </section>
      )}

      {clashes.length > 0 && (
        <section>
          <h3>중복 파일 선택</h3>
          {clashes.map(({ key, from, spots }) => (
            <fieldset key={key}>
              <legend>{spots.length === 1 ? spots[0]!.to : `${spots[0]!.to} 외 ${spots.length - 1}개`}</legend>
              {from.map((folder, n) => (
                <label key={n}>
                  <input type="radio" name={key} checked={keeps[key] === n} onChange={() => onChange({ ...placing, keeps: { ...keeps, [key]: n } })} />{' '}
                  {folder ? `${folder} 폴더의 파일` : '폴더 밖의 파일'}
                </label>
              ))}
              {spots.length > 1 && (
                <details>
                  <summary>겹치는 위치</summary>
                  <ul>
                    {spots.map((s) => (
                      <li key={s.to}>{s.to}</li>
                    ))}
                  </ul>
                </details>
              )}
            </fieldset>
          ))}
        </section>
      )}

      {unknown.length > 0 && (
        <section>
          <h3 className="warn">
            {wrong.length > 0
              ? `게임에 없는 파일 ${unknown.length}개`
              : out > 0
                ? `게임에 없어 제외한 파일 ${out}개`
                : `게임에 없는 파일 ${unknown.length}개 (입력한 폴더에 추가)`}
          </h3>
          <details>
            <summary>폴더 직접 입력</summary>
            <p className="muted">hd, global, local로 시작 · 비우면 제외</p>
            {unknown.length > 1 && (
              <div className="choose">
                <input
                  className="name"
                  aria-label="모든 파일의 폴더"
                  placeholder="모든 파일의 폴더"
                  spellCheck={false}
                  value={all}
                  onChange={(e) => setAll(e.target.value)}
                  // Enter 로 창 전체가 추가되지 않게 한다
                  onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
                />
                <button type="button" onClick={() => onChange({ ...placing, typed: Object.fromEntries(unknown.map((i) => [i, all])) })}>
                  모두 적용
                </button>
              </div>
            )}
            {unknown.map((i) => (
              <label key={i} className="choose">
                <span>{loose[i]!.name}</span>
                <span>
                  <input
                    className="name"
                    placeholder="예: hd/global/ui"
                    spellCheck={false}
                    aria-invalid={wrong.includes(i)}
                    value={typed[i] ?? ''}
                    onChange={(e) => onChange({ ...placing, typed: { ...typed, [i]: e.target.value } })}
                    onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
                  />
                  {wrong.includes(i) && <small className="err">hd, global, local로 시작</small>}
                </span>
              </label>
            ))}
          </details>
        </section>
      )}

      <p role="status" className={resolved.left + wrong.length > 0 ? 'warn' : 'muted'}>
        {resolved.left > 0
          ? `남은 선택 ${resolved.left}`
          : wrong.length > 0
            ? `잘못된 폴더 ${wrong.length}`
            : places.every((p) => p === null)
              ? '추가할 파일 없음'
              : `파일 ${loose.length}개 중 ${places.filter((p) => p !== null).length}개 추가`}
      </p>
    </div>
  );
}

/** 모두 정했고 넣을 파일이 있는지 */
export const isPlaced = ({ places, left, wrong }: Resolved) => places.length === 0 || (left === 0 && wrong.length === 0 && places.some((p) => p !== null));
