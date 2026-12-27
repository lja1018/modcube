import { useEffect, useMemo, useRef, useState, type Dispatch, type SetStateAction } from 'react';
import type { Backend, ImageConflict, Picture } from './backend.ts';
import { byFolder, chooseImages, filterImages, folderOf, imageSkins, nameOf, pickedOf, type ImageChoices } from './images.ts';

type Load = (image: ImageConflict, option: ImageConflict['options'][number]) => Promise<Picture | null>;

/** 큰 이미지가 섞여 있을 수 있어 최근에 본 것만 기억한다 */
const REMEMBER = 60;
const NONE: ImageChoices = new Map();
const kb = (bytes: number) => `${Math.max(1, Math.round(bytes / 1024)).toLocaleString()}KB`;
const place = (folder: string) => folder.replace(/^hd\/global\/ui\//i, '') || '맨 위 폴더';

/** 스킨끼리 충돌한 이미지를 나란히 보고, 어느 스킨 것을 쓸지 고른다 */
export function ImageConflicts({ images, order, history, setHistory, active, busy, load }: {
  images: ImageConflict[];
  /** 켜진 스킨을 목록 순서대로 */
  order: string[];
  /** 고를 때마다 앞의 상태를 쌓아 두고, 되돌리면 하나씩 뺀다. 맨 끝이 지금 고른 것 */
  history: ImageChoices[];
  setHistory: Dispatch<SetStateAction<ImageChoices[]>>;
  /** 다른 탭을 보는 동안에도 찾던 것과 보던 줄을 잃지 않게 숨겨만 둔다 */
  active: boolean;
  busy: boolean;
  load: Backend['image'];
}) {
  const fresh = useMemo(() => images.filter((i) => !i.saved).length, [images]);
  /** 전에 해결한 충돌과 새 충돌이 섞여 있다 */
  const mixed = fresh > 0 && fresh < images.length;
  const [query, setQuery] = useState('');
  const [onlyFresh, setOnlyFresh] = useState(mixed);
  const [note, setNote] = useState('');
  const choices = history.at(-1)!;
  const folders = useMemo(() => byFolder(filterImages(images, query, onlyFresh)), [images, query, onlyFresh]);
  const shown = useMemo(() => folders.flatMap((f) => f.images), [folders]);
  const [focused, setFocused] = useState<ImageConflict | null>(shown[0] ?? null);
  const list = useRef<HTMLDivElement>(null);
  const find = useRef<HTMLInputElement>(null);
  const byKey = useRef(false);

  const seen = useRef(new Map<string, Promise<Picture | null>>());
  const picture: Load = (image, option) => {
    const [all, key] = [seen.current, `${image.file}\n${option.id}`];
    const got = all.get(key) ?? load(image.file, option.skins[0]!).catch(() => null);
    all.delete(key);
    all.set(key, got);
    if (all.size > REMEMBER) all.delete(all.keys().next().value!);
    return got;
  };

  const choose = (image: ImageConflict, id: string) => {
    setFocused(image);
    setNote('');
    list.current?.focus();
    const old = choices.get(image.file);
    if (old?.hand && old.id === id) return;
    setHistory([...history, new Map(choices).set(image.file, { id, hand: true })]);
  };
  const all = (some: ImageConflict[], skin: string) => {
    const { choices: next, matched, kept } = chooseImages(some, choices, skin);
    if ([...next].some(([f, c]) => choices.get(f)?.id !== c.id)) setHistory([...history, next]);
    setNote(`이미지 ${matched}개를 '${skin}' 스킨 것으로 골랐습니다.${kept > 0 ? ` 직접 고른 ${kept}개는 그대로 뒀습니다.` : ''}`);
    list.current?.focus();
  };
  const undo = () => {
    setNote('');
    setHistory((all) => (all.length > 1 ? all.slice(0, -1) : all));
  };
  const reset = () => {
    setHistory([...history, NONE]);
    setNote('고른 것을 모두 지웠습니다. 되돌리기를 누르면 다시 돌아옵니다.');
    list.current?.focus();
  };

  const go = (to: number) => {
    const image = shown[Math.max(0, Math.min(to, shown.length - 1))];
    if (!image) return;
    byKey.current = true;
    setFocused(image);
  };
  const step = (by: 1 | -1) => {
    if (!focused || !shown.includes(focused)) return;
    const next = focused.options[focused.options.findIndex((o) => o.id === pickedOf(focused, choices)) + by];
    if (next) choose(focused, next.id);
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
  }, [active]);
  useEffect(() => {
    if (byKey.current) list.current?.querySelector('.focused')?.scrollIntoView({ block: 'nearest' });
    byKey.current = false;
  }, [focused]);

  return (
    <div className="tab" hidden={!active}>
      {mixed && <p><b>새 충돌 {fresh}개를 확인해 주세요.</b> 전에 해결한 충돌 {images.length - fresh}개는 그대로 채워 두었습니다.</p>}
      <p className="muted">
        여러 스킨이 같은 이미지를 다르게 바꿨습니다. 어느 스킨 것을 쓸지 고르세요. 고르지 않으면 목록에서 더 아래에 있는 스킨 것을 씁니다. 고른 것은 모드를 만들 때 저장되어 다음에도 그대로 씁니다.
      </p>
      <div className="filters">
        <input ref={find} type="search" className="name" aria-label="찾기" placeholder="이미지나 스킨 이름 찾기" value={query} onChange={(e) => setQuery(e.target.value)} />
        {mixed && <label><input type="checkbox" checked={onlyFresh} onChange={(e) => setOnlyFresh(e.target.checked)} /> 새 충돌만 보기</label>}
        <button type="button" disabled={busy || history.length === 1} onClick={undo}>되돌리기</button>
        <button type="button" disabled={busy || choices.size === 0} onClick={reset}>모두 처음으로</button>
        <span role="status">{note}</span>
      </div>

      <div ref={list} className="scroller conflicts images" tabIndex={0} role="group" aria-label="충돌한 이미지 목록">
        {folders.map(({ folder, images: some }) => (
          <section key={folder}>
            <h3 title={folder}>
              {place(folder)} <span className="muted">충돌 {some.length}개 · 모두 이 스킨 것으로</span>
              {imageSkins(some, order).map((s) => <button key={s} type="button" title={s} disabled={busy} onClick={() => all(some, s)}>{s}</button>)}
            </h3>
            {some.map((i) => (
              <div key={i.file} className={`image-row${i === focused ? ' focused' : ''}`} onClick={() => { setFocused(i); list.current?.focus(); }}>
                <div className="file" title={i.file}>{mixed && !i.saved && <span className="fresh">새 충돌</span>}{nameOf(i.file)}</div>
                <div className="image-options">
                  {i.options.map((o) => (
                    <button key={o.id} type="button" className="option" tabIndex={-1} disabled={busy} aria-pressed={o.id === pickedOf(i, choices)} title={o.skins.join(', ')} onClick={(e) => { e.stopPropagation(); choose(i, o.id); }}>
                      <Thumb image={i} option={o} load={picture} />
                      <small>{o.skins.join(', ')}</small>
                    </button>
                  ))}
                </div>
              </div>
            ))}
          </section>
        ))}
        {shown.length === 0 && <p className="muted none">찾는 이미지가 없습니다.</p>}
      </div>

      <div className="large" role="group" aria-label="크게 보고 고르기">
        {focused?.options.map((o) => (
          <button key={`${focused.file} ${o.id}`} type="button" className="option" disabled={busy} aria-pressed={o.id === pickedOf(focused, choices)} title={`${o.skins.join(', ')}\n${folderOf(focused.file)}`} onClick={() => choose(focused, o.id)}>
            <Shown image={focused} option={o} load={picture} whole />
            <small>{o.skins.join(', ')}</small>
          </button>
        ))}
      </div>
    </div>
  );
}

/** 이미지가 많을 수 있어 화면 가까이 왔을 때만 읽는다 */
function Thumb(props: { image: ImageConflict; option: ImageConflict['options'][number]; load: Load }) {
  const box = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const watch = new IntersectionObserver(([e]) => setNear(e!.isIntersecting), { root: box.current!.closest('.scroller'), rootMargin: '300px' });
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  return <div ref={box}>{near ? <Shown {...props} /> : <div className="picture" />}</div>;
}

/** `whole` 이면 여러 장이 이어진 이미지를 모두, 아니면 첫 장만 그린다 */
function Shown({ image, option, load, whole }: { image: ImageConflict; option: ImageConflict['options'][number]; load: Load; whole?: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [got, setGot] = useState<Picture | null | undefined>(undefined);
  useEffect(() => {
    let gone = false;
    void load(image, option).then((p) => !gone && setGot(p));
    return () => {
      gone = true;
    };
    // load 는 그릴 때마다 새로 만들어지지만 하는 일은 같다
  }, [image, option]);
  useEffect(() => {
    const el = canvas.current;
    if (!got || !el) return;
    el.width = whole ? got.width : Math.floor(got.width / got.frames);
    el.height = got.height;
    el.getContext('2d')!.putImageData(new ImageData(got.pixels, got.width, got.height), 0, 0);
  }, [got, whole]);
  return (
    <div className="picture">
      {got === null ? <span>미리 볼 수 없는 이미지입니다<br />{nameOf(image.file)} · {kb(option.bytes)}</span> : <canvas ref={canvas} />}
    </div>
  );
}
