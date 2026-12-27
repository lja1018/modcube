import { useEffect, useMemo, useRef, useState } from 'react';
import { AssetConflicts } from './AssetConflicts.tsx';
import type { Backend, Picks, Review } from './backend.ts';
import { rowsOf, savedChoices, toPicks, type Choices } from './conflicts.ts';
import { Dialog } from './Dialog.tsx';
import { ImageConflicts } from './ImageConflicts.tsx';
import { savedImages, toImagePicks, type ImageChoices } from './images.ts';
import { PartConflicts } from './PartConflicts.tsx';
import { savedParts, toPartPicks, type PartChoices } from './parts.ts';
import { WordConflicts } from './WordConflicts.tsx';

/** 어떤 스킨끼리 어디서 충돌했는지 보고, 어느 스킨 것을 쓸지 고르는 창 */
export function ConflictDialog({ backend, review, order, progress, error, onBuild, onStop, onClose }: {
  backend: Backend;
  review: Review;
  /** 켜진 스킨을 목록 순서대로 */
  order: string[];
  /** 만드는 중이면 끝낸 파일 수 */
  progress: { done: number; total: number } | null;
  error: string;
  onBuild: (picks: Picks) => void;
  onStop: () => void;
  onClose: () => void;
}) {
  const { images, parts, assets } = review;
  const rows = useMemo(() => rowsOf(review.files, review.saved), [review]);
  const [words, setWords] = useState<Choices[]>(() => [savedChoices(rows, review.saved)]);
  const [pictures, setPictures] = useState<ImageChoices[]>(() => [savedImages(images)]);
  const [placed, setPlaced] = useState<PartChoices[]>(() => [savedParts(parts)]);
  const [chosen, setChosen] = useState<ImageChoices[]>(() => [savedImages(assets)]);
  const tabs = useMemo(
    () =>
      [
        { id: 'words' as const, name: '문구', count: rows.length, fresh: rows.filter((r) => r.fresh).length },
        { id: 'images' as const, name: '이미지', count: images.length, fresh: images.filter((i) => !i.saved).length },
        { id: 'parts' as const, name: '배치·모델', count: parts.length, fresh: parts.filter((p) => !p.saved).length },
        { id: 'assets' as const, name: '룬 소리·글꼴', count: assets.length, fresh: assets.filter((a) => !a.saved).length },
      ].filter((t) => t.count > 0),
    [rows, images, parts, assets],
  );
  const total = rows.length + images.length + parts.length + assets.length;
  const fresh = tabs.reduce((n, t) => n + t.fresh, 0);
  const [tab, setTab] = useState((tabs.find((t) => t.fresh > 0) ?? tabs[0])?.id);
  const [note, setNote] = useState('');
  const busy = progress !== null;

  const build = () => onBuild({ fingerprint: review.fingerprint, files: toPicks(words.at(-1)!), images: toImagePicks(pictures.at(-1)!), parts: toPartPicks(parts, placed.at(-1)!), assets: toImagePicks(chosen.at(-1)!) });
  const close = () => {
    if (words.length + pictures.length + placed.length + chosen.length > 4) setNote('고른 것이 저장되지 않습니다. 그래도 닫으려면 취소를 누르세요.');
    else onClose();
  };

  const onKey = (e: KeyboardEvent) => {
    if (busy || e.isComposing || !(e.ctrlKey || e.metaKey) || e.code !== 'Enter') return;
    e.preventDefault();
    build();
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
  useEffect(() => setNote(''), [words, pictures, placed, chosen, tab]);

  return (
    <Dialog title={`충돌한 곳 ${total}개`} size="full" busy={busy} onClose={close}>
      {fresh === 0 && <p>전에 고른 대로 채워 두었습니다. 바꿀 것이 없으면 모드 만들기를 누르세요.</p>}
      {tabs.length > 1 && (
        <div className="tabs" role="tablist" aria-label="충돌한 것">
          {tabs.map((t) => (
            <button key={t.id} type="button" role="tab" aria-selected={t.id === tab} onClick={() => setTab(t.id)}>
              {t.name} {t.count}개{t.fresh > 0 && fresh < total && <b> · 새 충돌 {t.fresh}개</b>}
            </button>
          ))}
        </div>
      )}
      {rows.length > 0 && (
        <WordConflicts conflicts={rows} order={order} history={words} setHistory={setWords} active={tab === 'words'} busy={busy} loadSettled={() => backend.settled()} />
      )}
      {images.length > 0 && (
        <ImageConflicts images={images} order={order} history={pictures} setHistory={setPictures} active={tab === 'images'} busy={busy} load={backend.image} />
      )}
      {parts.length > 0 && (
        <PartConflicts parts={parts} order={order} history={placed} setHistory={setPlaced} active={tab === 'parts'} busy={busy} />
      )}
      {assets.length > 0 && (
        <AssetConflicts assets={assets} order={order} history={chosen} setHistory={setChosen} active={tab === 'assets'} busy={busy} backend={backend} />
      )}
      {error && <p className="err" role="alert">{error}</p>}
      {note && <p className="warn" role="status">{note}</p>}
      <div className="actions">
        {progress ? (
          <>
            <progress aria-label="모드 만들기 진행" max={progress.total || 1} value={progress.done} />
            <button type="button" onClick={onStop}>중단</button>
          </>
        ) : (
          <>
            <span className="muted">↑↓ 줄 이동 · ←→ 고르기 · {tab === 'words' && 'Enter 직접 쓰기 · '}Ctrl+Z 되돌리기 · {tab !== 'assets' && 'Ctrl+F 찾기 · '}Ctrl+Enter 모드 만들기</span>
            <button type="button" onClick={onClose}>취소</button>
            <button type="button" className="primary" onClick={build}>모드 만들기</button>
          </>
        )}
      </div>
    </Dialog>
  );
}
