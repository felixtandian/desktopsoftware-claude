import { useEffect } from 'react';
import { useChanges } from '../stores/changesStore';
import { useNotifications } from '../stores/notificationStore';
import { useUiStore } from '../stores/uiStore';
import { callsAreRunning, invoke } from './bridge';
import { WATCHED_EVENT, onBackendEvent } from './events';
import { placeNow } from './place';

/** How long the window has to be in the tray, and when to look again after a no. */
export const LET_GO_AFTER_MS = 10_000;
export const LOOK_AGAIN_MS = 20_000;

/**
 * Nothing would be lost without this page: no call, no job, no change waiting
 * to be saved, and no Undo that a new page would not offer any more.
 */
export function hasNothingToDo(): boolean {
  const { history } = useNotifications.getState();
  return (
    !callsAreRunning() &&
    useChanges.getState().changes.length === 0 &&
    !history.some((notice) => notice.running || (notice.undo?.kind === 'startupRestore' && !notice.undone))
  );
}

/**
 * In the tray the page is of no use, but it keeps the browser engine and its
 * memory, over 100 MB. After a moment it asks the shell to close it. The shell opens a new
 * one, at the same place, when somebody wants to see the window again.
 */
export function useLetGo(): void {
  useEffect(() => {
    let timer: number | undefined;
    let gone = false;
    let unlisten: (() => void) | undefined;
    const look = () => {
      timer = window.setTimeout(look, LOOK_AGAIN_MS);
      if (!hasNothingToDo()) return;
      void invoke<boolean>('window_let_go', { place: placeNow(useUiStore.getState().view) }).catch(() => {});
    };
    const watch = (watched: boolean) => {
      window.clearTimeout(timer);
      if (!watched) timer = window.setTimeout(look, LET_GO_AFTER_MS);
    };
    void onBackendEvent<boolean>(WATCHED_EVENT, watch).then((stop) => {
      if (gone) stop();
      else unlisten = stop;
    });
    return () => {
      gone = true;
      window.clearTimeout(timer);
      unlisten?.();
    };
  }, []);
}
