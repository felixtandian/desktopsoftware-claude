import { SlidersHorizontal } from 'lucide-react';
import { useEffect } from 'react';
import { cn } from '../../lib/cn';
import { useControlLevel } from '../../stores/controlLevel';
import { useNewOn } from '../../stores/highlights';
import { useUiStore } from '../../stores/uiStore';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { ViewId } from '../../types/models';
import { GROUP_LABEL, GROUP_ORDER, ROUTES } from '../app-shell/routes';
import { StatusDot } from '../ui/Display';
import { NewCount } from '../ui/NewMark';
import { Switch } from '../ui/Switch';
import { WidgetsLogo } from '../widgets/WidgetsLogo';
import { AGREED } from '../widgets/agreed';
import { Label, NavItem } from './NavItem';

const HIDDEN = ROUTES.filter((route) => GROUP_ORDER.widgets.slice(1).includes(route.group)).map((route) => route.id);

/**
 * The sidebar of the widgets. Minimal control has its few pages; Advanced
 * control all of them, in the order of what you see, what opens and how it
 * works. Nothing has to be unfolded.
 */
export function WidgetNav({ view, expanded, onSelect }: { view: ViewId; expanded: boolean; onSelect: (view: ViewId) => void }) {
  const advanced = useControlLevel((s) => s.level === 'advanced');
  const setLevel = useControlLevel((s) => s.setLevel);
  // What is new on the pages that Minimal control leaves out.
  const beyond = useNewOn({ views: HIDDEN });
  const groups = advanced ? GROUP_ORDER.widgets : GROUP_ORDER.widgets.slice(0, 1);
  return (
    <>
      {groups.map((group, index) => (
        <div key={group} className="flex flex-col gap-0.5" role="group" aria-label={index > 0 ? GROUP_LABEL[group] : undefined}>
          {index > 0 && (expanded
            ? <p className="px-3 pb-1 pt-3.5 text-[11.5px] font-medium text-faint" aria-hidden>{GROUP_LABEL[group]}</p>
            : <span className="mx-auto my-2 h-px w-6" style={{ background: 'var(--border)' }} aria-hidden />)}
          {ROUTES.filter((route) => route.group === group).map((route) => (
            <NavItem key={route.id} route={route} expanded={expanded} active={view === route.id} badge={undefined} onSelect={() => onSelect(route.id)} />
          ))}
        </div>
      ))}
      {!advanced && expanded && (
        <button
          type="button" onClick={() => setLevel('advanced')}
          className={cn('relative mt-3 flex flex-col gap-0.5 rounded-[14px] border border-dashed border-[var(--border-strong)] px-3 py-2.5 text-left transition-colors hover:bg-[var(--hover)]', beyond > 0 && 'is-new')}
        >
          <NewCount count={beyond} className="absolute right-2 top-2" />
          <span className="flex items-center gap-2 text-[12.5px] font-semibold text-text"><SlidersHorizontal size={14} className="text-accent" aria-hidden /> Want more?</span>
          <span className="text-[11.5px] leading-snug text-muted">Advanced control shows every option of the bar, the look, panels and keys.</span>
        </button>
      )}
    </>
  );
}

/** Bottom card in Widgets mode: whether they are on, with the switch for it. */
export function WidgetsCard({ expanded }: { expanded: boolean }) {
  const navigate = useUiStore((s) => s.navigate);
  const { status, busy, start, stop, refresh } = useWidgetsStore();
  // Also right on pages that don't look by themselves, such as Settings.
  useEffect(() => void refresh(), [refresh]);
  const text = !status ? 'Checking…' : busy === 'start' || busy === 'try' ? 'Turning on…' : busy === 'stop' ? 'Turning off…' : status.trial ? 'Trying them' : status.running ? 'On' : 'Off';
  const change = () => {
    if (status?.running) void stop();
    // The first page asks once before it takes the place of the taskbar.
    else if (localStorage.getItem(AGREED)) void start(false);
    else navigate('widgets');
  };
  return (
    <div className={cn('flex w-full items-center gap-2 rounded-[16px] p-2', !expanded && 'justify-center')} style={{ background: expanded ? 'var(--surface-sunken)' : undefined }}>
      <button type="button" onClick={() => navigate('widgets')} aria-label={`Widgets: ${text}`} className="flex min-w-0 flex-1 items-center gap-3 rounded-[12px] text-left">
        <WidgetsLogo size={36} className={cn('transition-opacity', status && !status.running && 'opacity-60')} />
        <Label show={expanded} className="flex min-w-0 flex-col">
          <span className="text-[12px] font-semibold text-text">Widgets</span>
          <span className="flex items-center gap-1.5 text-[11px] text-muted">
            {status?.running && <StatusDot tone={status.trial ? 'accent' : 'good'} />}
            {text}
          </span>
        </Label>
      </button>
      {expanded && status && <Switch label="Widgets" checked={status.running} disabled={busy !== null || (!status.running && (!status.available || status.support === 'none'))} onChange={change} />}
    </div>
  );
}
