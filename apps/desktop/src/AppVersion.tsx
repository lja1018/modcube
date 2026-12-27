import { useCallback, useEffect, useState } from 'react';
import type { Backend } from './backend.ts';

type State = { at: 'idle' | 'checking' | 'failed' } | { at: 'found'; version: string } | { at: 'receiving'; version: string; done: number; total: number };

/** 앱 버전과 업데이트. 켤 때 한 번 저절로 검사한다 */
export function AppVersion({ backend, blocked, onReceiving, say }: {
  backend: Backend;
  /** 다른 일을 하는 중이라 업데이트할 수 없다 */
  blocked: boolean;
  onReceiving: (receiving: boolean) => void;
  say: (text: string, bad?: boolean) => void;
}) {
  const [version, setVersion] = useState('');
  const [state, setState] = useState<State>({ at: 'idle' });

  const check = useCallback(
    async (byHand: boolean) => {
      setState({ at: 'checking' });
      try {
        const found = await backend.checkUpdate();
        setState(found === null ? { at: 'idle' } : { at: 'found', version: found });
      } catch {
        // 저절로 검사한 것이면 알리지 않는다
        setState({ at: byHand ? 'failed' : 'idle' });
      }
    },
    [backend],
  );

  useEffect(() => {
    backend.ready().then(setVersion, () => {});
    void check(false);
  }, [backend, check]);

  const update = async (version: string) => {
    onReceiving(true);
    setState({ at: 'receiving', version, done: 0, total: 0 });
    try {
      // 잘 되면 앱이 다시 켜지므로 받는 중인 채로 둔다
      await backend.installUpdate((done, total) => setState({ at: 'receiving', version, done, total }));
    } catch (e) {
      say(String(e), true);
      setState({ at: 'found', version });
      onReceiving(false);
    }
  };

  return (
    <span className="version" role="status">
      {state.at === 'checking' && '확인 중…'}
      {state.at === 'failed' && '확인 실패'}
      {state.at === 'idle' && version && `v${version}`}
      {(state.at === 'idle' || state.at === 'failed') && (
        <button type="button" className="link" aria-label="업데이트 확인" title="업데이트 확인" onClick={() => void check(true)}>
          ↻
        </button>
      )}
      {(state.at === 'found' || state.at === 'receiving') && `v${state.version}`}
      {state.at === 'found' && (
        <button type="button" className="primary" disabled={blocked} onClick={() => void update(state.version)}>
          업데이트
        </button>
      )}
      {state.at === 'receiving' && <progress aria-label="업데이트 받기" max={state.total || 1} value={state.done} />}
    </span>
  );
}
