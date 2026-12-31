import { useEffect, useState } from 'react';
import { invoke } from '../../lib/bridge';
import { STORE } from '../../lib/edition';
import { WIDGETS_ON_EVENT, onBackendEvent } from '../../lib/events';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';

/**
 * Once, after the first start has turned the widgets on: what happened, and the way back. The Store edition turns
 * nothing on by itself and asks here.
 */
export function WidgetsAreOn() {
  const [open, setOpen] = useState(false);
  const busy = useWidgetsStore((s) => s.busy);
  const error = useWidgetsStore((s) => s.error);
  const stop = useWidgetsStore((s) => s.stop);
  const start = useWidgetsStore((s) => s.start);
  const navigate = useUiStore((s) => s.navigate);
  useEffect(() => {
    let gone = false;
    let unlisten: (() => void) | undefined;
    // They may have come up before this page did, or come up later.
    const ask = () => void invoke<boolean>('widgets_introduce').then((now) => { if (now && !gone) setOpen(true); }).catch(() => {});
    void onBackendEvent(WIDGETS_ON_EVENT, ask).then((stopListening) => {
      if (gone) stopListening();
      else unlisten = stopListening;
      ask();
    });
    return () => {
      gone = true;
      unlisten?.();
    };
  }, []);
  const close = () => setOpen(false);
  const off = async () => {
    await stop();
    // If that went wrong, the message stays here with the button to try again.
    if (!useWidgetsStore.getState().error) close();
  };
  const on = async () => {
    await start(false);
    if (!useWidgetsStore.getState().error) close();
  };
  const look = () => {
    close();
    navigate('widgets');
  };
  if (STORE) {
    return (
      <Dialog
        open={open}
        onClose={close}
        title="Turn on your new taskbar?"
        busy={busy !== null}
        description={
          <span className="flex flex-col gap-2">
            <span>The widgets take the place of the Windows taskbar and Start, give your windows a glass background and come back when you sign in.</span>
            <span>You can turn them off any time under Widgets, and everything is as it was before.</span>
            {error && <span role="alert" className="font-medium text-bad">{error}</span>}
          </span>
        }
        footer={
          <>
            <Button variant="ghost" onClick={close} disabled={busy !== null}>Not now</Button>
            <Button variant="secondary" onClick={look} disabled={busy !== null}>Look first</Button>
            <Button variant="primary" onClick={() => void on()} loading={busy === 'start'}>Turn on</Button>
          </>
        }
      />
    );
  }
  return (
    <Dialog
      open={open}
      onClose={close}
      title="Your new taskbar is on"
      busy={busy !== null}
      description={
        <span className="flex flex-col gap-2">
          <span>The widgets take the place of the Windows taskbar and Start, and your windows have a glass background.</span>
          <span>Don’t like it? Turn it off here or any time under Widgets, and everything is as it was before. No system file is changed.</span>
          {error && <span role="alert" className="font-medium text-bad">{error}</span>}
        </span>
      }
      footer={
        <>
          <Button variant="ghost" onClick={() => void off()} loading={busy === 'stop'}>Turn off</Button>
          <Button variant="secondary" onClick={look} disabled={busy !== null}>Change the look</Button>
          <Button variant="primary" onClick={close} disabled={busy !== null}>Keep it</Button>
        </>
      }
    />
  );
}
