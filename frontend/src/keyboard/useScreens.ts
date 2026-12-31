import { useEffect, useState } from 'react';
import { invoke } from '../lib/bridge';
import { onBackendEvent } from '../lib/events';
import { KEYBOARD_SCREENS_EVENT } from './types';

/** Asks the shell, and again whenever monitors or the taskbar change. */
export function useScreenAnswer<T>(command: 'keyboard_monitors', refresh?: unknown): T | null {
  const [answer, setAnswer] = useState<T | null>(null);
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    const ask = () =>
      void invoke<T>(command)
        .then((found) => !disposed && found && setAnswer(found))
        .catch(() => {});
    ask();
    void onBackendEvent(KEYBOARD_SCREENS_EVENT, ask).then((fn) => {
      if (disposed) fn();
      else unlisten = fn;
    });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [command, refresh]);
  return answer;
}
