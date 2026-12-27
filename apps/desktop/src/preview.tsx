import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react';
import type { Picture } from './backend.ts';
import { colored } from './conflicts.ts';

/** 소리를 하나씩 들려준다. 듣는 중인 것을 다시 누르면 멈춘다 */
export function usePlayer(onError: (text: string) => void) {
  const [playing, setPlaying] = useState<string | null>(null);
  const now = useRef<{ audio: HTMLAudioElement; url: string } | null>(null);
  /** 늦게 읽힌 예전 소리가 나지 않게 한다 */
  const turn = useRef(0);

  const stop = useCallback(() => {
    turn.current++;
    if (now.current) {
      now.current.audio.pause();
      URL.revokeObjectURL(now.current.url);
      now.current = null;
    }
    setPlaying(null);
  }, []);
  useEffect(() => stop, [stop]);

  const play = async (key: string, load: () => Promise<Blob>) => {
    const again = playing === key;
    stop();
    if (again) return;
    const mine = turn.current;
    setPlaying(key);
    try {
      const url = URL.createObjectURL(await load());
      if (mine !== turn.current) {
        URL.revokeObjectURL(url);
        return;
      }
      const audio = new Audio(url);
      now.current = { audio, url };
      audio.onended = stop;
      await audio.play();
    } catch {
      if (mine !== turn.current) return;
      stop();
      onError('재생할 수 없습니다');
    }
  };
  return { playing, play, stop };
}

export type FontData = ConstructorParameters<typeof FontFace>[1];

let count = 0;

/** 글꼴로 쓴 예문. `id` 가 바뀔 때만 다시 읽는다 */
export function FontSample({ id, load }: { id: string; load: () => Promise<FontData> }) {
  const [family, setFamily] = useState<string | null | undefined>(undefined);
  const latest = useRef(load);
  useEffect(() => {
    latest.current = load;
  });
  useEffect(() => {
    let face: FontFace | undefined;
    let gone = false;
    setFamily(undefined);
    void (async () => {
      try {
        const name = `sample-${++count}`;
        const got = await new FontFace(name, await latest.current()).load();
        if (gone) return;
        face = got;
        document.fonts.add(got);
        setFamily(name);
      } catch {
        if (!gone) setFamily(null);
      }
    })();
    return () => {
      gone = true;
      if (face) document.fonts.delete(face);
    };
  }, [id]);
  if (family === null) return <span className="muted">미리보기 없음</span>;
  return <span className="sample" style={{ fontFamily: family, visibility: family ? undefined : 'hidden' }}>조드 룬 · 최고급 갑옷 · Zod Rune 123</span>;
}

/** 게임 글자색을 입힌 문구 */
export function GameText({ text }: { text: string }) {
  if (!text) return <span className="muted">(빈 글자)</span>;
  return colored(text).map((p, n) => <span key={n} style={{ color: p.color }}>{p.text}</span>);
}

/** 이미지가 많을 수 있어 화면 가까이 왔을 때만 읽는다 */
export function Near({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const [near, setNear] = useState(false);
  useEffect(() => {
    const watch = new IntersectionObserver(([e]) => setNear(e!.isIntersecting), { root: box.current!.closest('.scroller'), rootMargin: '300px' });
    watch.observe(box.current!);
    return () => watch.disconnect();
  }, []);
  return <div ref={box}>{near ? children : <div className="picture" />}</div>;
}

/** 게임 이미지. `id` 가 바뀔 때만 다시 읽고, 읽지 못하면 `children` 을 보인다. `whole` 이면 여러 장이 이어진 것을 모두, 아니면 첫 장만 그린다 */
export function PictureView({ id, load, whole, children }: { id: string; load: () => Promise<Picture | null>; whole?: boolean; children: ReactNode }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const [got, setGot] = useState<Picture | null | undefined>(undefined);
  useEffect(() => {
    let gone = false;
    load().catch(() => null).then((p) => !gone && setGot(p));
    return () => {
      gone = true;
    };
    // load 는 그릴 때마다 새로 만들어지지만 하는 일은 같다
  }, [id]);
  useEffect(() => {
    const el = canvas.current;
    if (!got || !el) return;
    el.width = whole ? got.width : Math.floor(got.width / got.frames);
    el.height = got.height;
    el.getContext('2d')!.putImageData(new ImageData(got.pixels, got.width, got.height), 0, 0);
  }, [got, whole]);
  return <div className="picture">{got === null ? children : <canvas ref={canvas} />}</div>;
}
