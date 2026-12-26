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
      <p className="muted">폴더 없이 파일만 들어 있어서, 이름이 같은 게임 파일을 찾아 넣을 자리를 정합니다.</p>

      {sure.length > 0 && (
        <details>
          <summary>파일 {sure.length}개는 들어갈 자리를 찾았습니다. 눌러서 보기</summary>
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
          <h3>어디에 넣을지 골라 주세요</h3>
          <p className="muted">게임의 여러 폴더에 이름이 같은 파일이 있습니다.</p>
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
                  aria-label={`${title} 넣을 폴더`}
                  value={pick === undefined ? '' : pick === null ? 'out' : `in:${pick}`}
                  onChange={(e) => onChange({ ...placing, picks: { ...picks, [key]: e.target.value === 'out' ? null : e.target.value.slice(3) } })}
                >
                  <option value="" disabled>
                    폴더를 골라 주세요
                  </option>
                  {folders.map((f) => (
                    <option key={f} value={`in:${f}`}>
                      {f}
                    </option>
                  ))}
                  <option value="out">넣지 않고 빼기</option>
                </select>
              </div>
            );
          })}
        </section>
      )}

      {clashes.length > 0 && (
        <section>
          <h3>어느 파일을 쓸지 골라 주세요</h3>
          <p className="muted">같은 자리에 들어갈 파일이 둘 이상 있습니다. 고르지 않은 쪽은 빠집니다.</p>
          {clashes.map(({ key, from, spots }) => (
            <fieldset key={key}>
              <legend>{spots.length === 1 ? spots[0]!.to : `${spots[0]!.to} 등 ${spots.length}자리`}</legend>
              {from.map((folder, n) => (
                <label key={n}>
                  <input type="radio" name={key} checked={keeps[key] === n} onChange={() => onChange({ ...placing, keeps: { ...keeps, [key]: n } })} />{' '}
                  {folder ? `${folder} 폴더에 있는 것` : '폴더 밖에 있는 것'}
                </label>
              ))}
              {spots.length > 1 && (
                <details>
                  <summary>겹치는 자리 보기</summary>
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
              ? `게임에 없는 이름의 파일이 ${unknown.length}개 있습니다`
              : out > 0
                ? `게임에 없는 이름이라 빠지는 파일이 ${out}개 있습니다`
                : `게임에 없는 이름의 파일 ${unknown.length}개도 적어 주신 폴더에 넣습니다`}
          </h3>
          {out > 0 && <p>스킨을 만든 사람이 새로 넣은 그림이라면, 빼고 추가했을 때 게임에서 그 그림이 안 나올 수 있습니다. 어느 폴더에 넣는지 알고 있으면 직접 적어 주세요.</p>}
          <details>
            <summary>넣을 폴더 직접 적기</summary>
            <p className="muted">hd, global, local 중 하나로 시작하는 폴더를 적어 주세요. 비워 둔 파일은 빠집니다.</p>
            {unknown.length > 1 && (
              <div className="choose">
                <input
                  className="name"
                  aria-label="모든 파일을 넣을 폴더"
                  placeholder="모두 같은 폴더에 넣으려면 여기에 적어 주세요"
                  spellCheck={false}
                  value={all}
                  onChange={(e) => setAll(e.target.value)}
                  // Enter 로 창 전체가 추가되지 않게 한다
                  onKeyDown={(e) => e.key === 'Enter' && e.preventDefault()}
                />
                <button type="button" onClick={() => onChange({ ...placing, typed: Object.fromEntries(unknown.map((i) => [i, all])) })}>
                  모두 이 폴더로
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
                  {wrong.includes(i) && <small className="err">hd, global, local 중 하나로 시작해야 합니다</small>}
                </span>
              </label>
            ))}
          </details>
        </section>
      )}

      <p role="status" className={resolved.left + wrong.length > 0 ? 'warn' : 'muted'}>
        {resolved.left > 0
          ? `아직 고르지 않은 것이 ${resolved.left}개 있습니다. 모두 골라야 추가할 수 있습니다.`
          : wrong.length > 0
            ? `직접 적은 폴더 중 ${wrong.length}개를 고쳐야 추가할 수 있습니다.`
            : places.every((p) => p === null)
              ? '넣을 파일이 하나도 없습니다. 파일을 넣을 폴더를 정해 주세요.'
              : `파일 ${loose.length}개 중 ${places.filter((p) => p !== null).length}개를 넣습니다.`}
      </p>
    </div>
  );
}

/** 모두 정했고 넣을 파일이 있는지 */
export const isPlaced = ({ places, left, wrong }: Resolved) => places.length === 0 || (left === 0 && wrong.length === 0 && places.some((p) => p !== null));
