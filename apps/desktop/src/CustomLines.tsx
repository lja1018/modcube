import { useState } from 'react';
import type { Backend, Custom, CustomSound } from './backend.ts';
import { Dialog } from './Dialog.tsx';
import { FontSample, usePlayer } from './preview.tsx';
import { freeRange, rangeText, RUNES, runeName } from './runes.ts';

const FONTS = ['kodia', 'irisl', 'blizzardglobaltcunicode'];

/** 직접 지정한 룬 소리와 글꼴. 모드 만들기 칸에 한 줄씩 보이고, 창을 열어 바꾼다 */
export function CustomLines({ backend, custom, busy, run }: {
  backend: Backend;
  custom: Custom;
  busy: boolean;
  /** 차례를 지켜 실행하고 상태를 다시 받는다 */
  run: (work?: () => Promise<unknown>) => Promise<void>;
}) {
  const [open, setOpen] = useState<'sound' | 'font' | null>(null);
  const { sounds, font } = custom;
  const text = sounds.map((s) => `${rangeText(s.from, s.to)} ${s.name}`).join(', ');
  return (
    <>
      <div className="line">
        <span className="label">룬 소리</span>
        <span className={sounds.length > 0 ? 'path' : 'path muted'} title={text}>{text || '지정한 소리가 없습니다'}</span>
        <button type="button" className="push" disabled={busy} onClick={() => setOpen('sound')}>룬 소리 지정</button>
      </div>
      <div className="line">
        <span className="label">글꼴</span>
        <span className={font ? 'path' : 'path muted'}>{font ? font.name : '지정한 글꼴이 없습니다'}</span>
        <button type="button" className="push" disabled={busy} onClick={() => setOpen('font')}>글꼴 지정</button>
      </div>
      {open === 'sound' && <SoundDialog backend={backend} sounds={sounds} run={run} onClose={() => setOpen(null)} />}
      {open === 'font' && <FontDialog backend={backend} font={font} run={run} onClose={() => setOpen(null)} />}
    </>
  );
}

interface Props {
  backend: Backend;
  run: (work?: () => Promise<unknown>) => Promise<void>;
  onClose: () => void;
}

function SoundDialog({ backend, sounds, run, onClose }: Props & { sounds: CustomSound[] }) {
  const [error, setError] = useState('');
  const { playing, play, stop } = usePlayer(setError);
  const attempt = (work: () => Promise<unknown>) => {
    setError('');
    return work().catch((e) => setError(String(e)));
  };
  const add = () => attempt(async () => {
    const [path] = await backend.pick('sound');
    const { from, to } = freeRange(sounds);
    if (path !== undefined) await run(() => backend.addSound(path, from, to));
  });
  /** 시작이 끝보다 뒤로 가면 다른 쪽도 같이 옮긴다 */
  const place = (s: CustomSound, from: number, to: number) => void attempt(() => run(() => backend.placeSound(s.id, from, to)));
  const runes = RUNES.map((_, n) => <option key={n} value={n + 1}>{runeName(n + 1)}</option>);

  return (
    <Dialog title="룬 소리 지정" size="wide" onClose={onClose}>
      <p>룬이 떨어질 때 나는 소리를 바꿉니다. 룬마다 다르게 넣을 수 있습니다.</p>
      <p className="muted">스킨에 든 소리와 겹치면 모드를 만들 때 고를 수 있습니다.</p>
      {sounds.length > 0 && (
        <ul className="sounds">
          {sounds.map((s) => (
            <li key={s.id}>
              <select aria-label={`${s.name} 첫 룬`} value={s.from} onChange={(e) => place(s, Number(e.target.value), Math.max(Number(e.target.value), s.to))}>{runes}</select>
              부터
              <select aria-label={`${s.name} 마지막 룬`} value={s.to} onChange={(e) => place(s, Math.min(s.from, Number(e.target.value)), Number(e.target.value))}>{runes}</select>
              까지
              <span className="path" title={s.name}>{s.name}</span>
              <button type="button" onClick={() => void play(s.id, () => backend.customSound(s.id))}>{playing === s.id ? '멈추기' : '듣기'}</button>
              <button type="button" aria-label={`${s.name} 빼기`} onClick={() => { stop(); void attempt(() => run(() => backend.removeSound(s.id))); }}>빼기</button>
            </li>
          ))}
        </ul>
      )}
      {sounds.some((s, n) => sounds.slice(n + 1).some((o) => s.from <= o.to && o.from <= s.to)) && <p className="warn">범위가 겹치는 룬에서는 아래쪽 소리가 납니다.</p>}
      <button type="button" onClick={() => void add()}>소리 파일 추가</button> <span className="muted">flac 파일만 됩니다</span>
      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions">
        <button type="button" className="primary" onClick={onClose}>확인</button>
      </div>
    </Dialog>
  );
}

function FontDialog({ backend, font, run, onClose }: Props & { font: Custom['font'] }) {
  const [error, setError] = useState('');
  const attempt = async (work: () => Promise<unknown>) => {
    setError('');
    await work().catch((e) => setError(String(e)));
  };
  const pick = () => attempt(async () => {
    const [path] = await backend.pick('font');
    if (path !== undefined) await run(() => backend.setFont(path));
  });
  const target = (name: string, on: boolean) =>
    attempt(() => run(() => backend.setFontTargets(FONTS.filter((f) => (f === name ? on : font!.targets.includes(f))))));

  return (
    <Dialog title="글꼴 지정" size="wide" onClose={onClose}>
      <p>게임에 나오는 글자의 글꼴을 바꿉니다.</p>
      <p className="muted">스킨에 든 글꼴과 겹치면 모드를 만들 때 고를 수 있습니다.</p>
      {font && (
        <>
          <div className="font-now">
            <b>{font.name}</b>
            <FontSample id={font.id} load={() => backend.customFont()} />
          </div>
          {font.hangul === 'none' && <p className="err">한글이 없는 글꼴입니다. 게임에서 한글이 안 보일 수 있습니다.</p>}
          {font.hangul === 'some' && <p className="warn">한글이 일부 빠진 글꼴입니다. 게임에서 안 보이는 글자가 있을 수 있습니다.</p>}
          <fieldset className="targets">
            <legend>바꿀 게임 글꼴</legend>
            {FONTS.map((f) => (
              <label key={f}>
                <input type="checkbox" checked={font.targets.includes(f)} disabled={font.targets.length === 1 && font.targets[0] === f} onChange={(e) => void target(f, e.target.checked)} /> {f}
              </label>
            ))}
            <span className="muted">안 바뀐 글자가 있으면 다른 것도 체크해 보세요.</span>
          </fieldset>
        </>
      )}
      <button type="button" onClick={() => void pick()}>{font ? '다른 글꼴 고르기' : '글꼴 파일 고르기'}</button>{' '}
      {font && <button type="button" onClick={() => void attempt(() => run(() => backend.setFont(null)))}>글꼴 빼기</button>}{' '}
      <span className="muted">ttf 파일만 됩니다</span>
      {error && <p className="err" role="alert">{error}</p>}
      <div className="actions">
        <button type="button" className="primary" onClick={onClose}>확인</button>
      </div>
    </Dialog>
  );
}
