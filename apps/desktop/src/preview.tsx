import { useCallback, useEffect, useRef, useState } from 'react';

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
      onError('재생할 수 없는 소리입니다');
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
  if (family === null) return <span className="muted">미리 볼 수 없는 글꼴입니다</span>;
  return <span className="sample" style={{ fontFamily: family, visibility: family ? undefined : 'hidden' }}>조드 룬 · 최고급 갑옷 · Zod Rune 123</span>;
}
