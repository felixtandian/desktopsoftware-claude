import { ShieldAlert } from 'lucide-react';
import { restartAsAdmin } from '../../lib/elevation';
import { STORE } from '../../lib/edition';
import { Button } from '../ui/Button';

/** Shown when an action on the page needs administrator rights. */
export function AdminBanner({ what, rest = 'Scanning and viewing work without them.' }: { what: string; rest?: string }) {
  return (
    <div className="flex flex-wrap items-center gap-3 rounded-[var(--r-md)] border px-4 py-3" style={{ borderColor: 'rgb(var(--warn-rgb) / 0.35)', background: 'rgb(var(--warn-rgb) / 0.08)' }}>
      <ShieldAlert size={18} className="shrink-0 text-warn" aria-hidden />
      <p className="min-w-0 flex-1 text-[12.5px] text-muted">
        <span className="font-semibold text-text">Administrator rights needed.</span> {what} {rest}
      </p>
      {!STORE && (
        <Button size="sm" variant="secondary" onClick={restartAsAdmin}>
          Restart as administrator
        </Button>
      )}
    </div>
  );
}
