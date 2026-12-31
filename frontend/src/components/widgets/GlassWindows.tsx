import { AppWindow, RefreshCw, Search, X } from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import type { ReactNode } from 'react';
import { invoke } from '../../lib/bridge';
import { useWidgetsStore } from '../../stores/widgetsStore';
import type { WidgetOptions, WidgetProgram } from '../../types/widgets';
import { Button, IconButton } from '../ui/Button';
import { Badge } from '../ui/Display';
import { Switch } from '../ui/Switch';
import { GLASS_APPS, hasGlass, mergePrograms, switchGlass } from './catalog';
import { SHORT_NAME } from '../../lib/edition';

/** With more apps than this, there is a search. */
const SEARCH_FROM = 8;

/** Programs from the app's backend, and whether they could be read. */
function usePrograms(command: 'widgets_programs' | 'widgets_windows_apps') {
  const [programs, setPrograms] = useState<WidgetProgram[] | null>(null);
  const [failed, setFailed] = useState(false);
  const load = useCallback(() => {
    void invoke<WidgetProgram[]>(command)
      .then((list) => {
        setPrograms(list);
        setFailed(false);
      })
      .catch(() => setFailed(true));
  }, [command]);
  useEffect(load, [load]);
  return { programs, failed, load, setPrograms };
}

function Failed({ onRetry }: { onRetry: () => void }) {
  return (
    <p role="alert" className="flex flex-wrap items-center gap-3 text-[12px] text-bad">
      The list of apps could not be read.
      <Button size="sm" variant="secondary" icon={RefreshCw} onClick={onRetry}>Try again</Button>
    </p>
  );
}

function List({ label, children }: { label: string; children: ReactNode }) {
  return (
    <ul className="flex max-h-72 flex-col divide-y divide-[var(--border)] overflow-y-auto rounded-[12px] px-3" style={{ background: 'var(--surface-sunken)' }} aria-label={label}>
      {children}
    </ul>
  );
}

/** Kinds of windows by name, and the switch for all other programs. */
export function GlassNamed({ options, disabled }: { options: WidgetOptions; disabled: boolean }) {
  const set = useWidgetsStore((s) => s.set);
  const chosen = options.glassApps;
  const toggle = (id: string) => set('glassApps', chosen.includes(id) ? chosen.filter((app) => app !== id) : [...chosen, id]);
  return (
    <ul className="flex flex-col divide-y divide-[var(--border)]" aria-label="Windows with glass">
      {GLASS_APPS.map(({ id, label, hint, icon: Icon }) => (
        <li key={id} className="flex items-center gap-3 py-2">
          <Icon size={17} className={chosen.includes(id) ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
          <div className="min-w-0 flex-1">
            <p className="text-[13px] font-medium text-text">{label}</p>
            {hint && <p className="text-[11.5px] leading-snug text-muted">{hint}</p>}
          </div>
          <Switch label={`Glass for ${label}`} checked={chosen.includes(id)} disabled={disabled} onChange={() => toggle(id)} />
        </li>
      ))}
    </ul>
  );
}

/** A switch for each app that comes with Windows. It works with "every other app" on or off. */
export function GlassOfWindowsApps({ options, disabled }: { options: WidgetOptions; disabled: boolean }) {
  const apply = useWidgetsStore((s) => s.apply);
  const { programs, failed, load } = usePrograms('widgets_windows_apps');
  if (failed) return <Failed onRetry={load} />;
  if (!programs) return <p className="text-[12px] text-muted">Looking for them…</p>;
  if (programs.length === 0) return <p className="text-[12px] text-muted">None were found.</p>;
  const change = (files: string[], on: boolean) => apply(switchGlass(options, files, on));
  const every = programs.map(({ file }) => file);
  const on = every.filter((file) => hasGlass(options, file));
  return (
    <div className="flex flex-col gap-2">
      <div className="flex gap-2">
        <Button size="sm" disabled={disabled || on.length === every.length} onClick={() => change(every, true)}>All on</Button>
        <Button size="sm" disabled={disabled || on.length === 0} onClick={() => change(every, false)}>All off</Button>
      </div>
      <List label="Apps that come with Windows">
        {programs.map(({ file, name }) => (
          <li key={file} className="flex items-center gap-3 py-2">
            <AppWindow size={15} className={on.includes(file) ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
            <span className="min-w-0 flex-1 truncate text-[12.5px] font-medium text-text">{name}</span>
            <Switch label={`Glass for ${name}`} checked={on.includes(file)} disabled={disabled} onChange={() => change([file], !on.includes(file))} />
          </li>
        ))}
      </List>
    </div>
  );
}

/** A switch for each program that counts as "every other app". New ones have glass until they are switched off here. */
export function GlassPrograms({ options, disabled }: { options: WidgetOptions; disabled: boolean }) {
  const set = useWidgetsStore((s) => s.set);
  const without = options.glassExcept;
  const { programs: known, failed, load, setPrograms } = usePrograms('widgets_programs');
  const { programs: named } = usePrograms('widgets_windows_apps');
  const [query, setQuery] = useState('');
  useEffect(() => {
    // Whoever opens a program comes back to see it running.
    window.addEventListener('focus', load);
    return () => window.removeEventListener('focus', load);
  }, [load]);
  const forget = (file: string) => void invoke<WidgetProgram[]>('widgets_forget_program', { file }).then(setPrograms).catch(() => {});
  // Those of Windows are in the list above.
  const all = mergePrograms(known ?? [], without).filter(({ file }) => !(named ?? []).some((app) => app.file === file));
  const words = query.trim().toLowerCase();
  const shown = all.filter(({ file, name }) => `${name} ${file}`.toLowerCase().includes(words));
  return (
    <div className="flex flex-col gap-2">
      <p className="text-[11.5px] leading-snug text-muted">Every app you have opened while {SHORT_NAME} was running, also in the tray. Switch off the ones that are to stay as they are.</p>
      {failed && <Failed onRetry={load} />}
      <div className="flex items-center gap-2">
        {all.length > SEARCH_FROM && (
          <div className="relative min-w-0 flex-1">
            <Search size={14} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-muted" aria-hidden />
            <input className="field h-9 w-full pl-9 text-[12.5px]" value={query} placeholder="Search these apps" aria-label="Search these apps" onChange={(event) => setQuery(event.target.value)} />
          </div>
        )}
        <Button size="sm" variant="ghost" icon={RefreshCw} onClick={load}>Look again</Button>
      </div>
      <List label="Your own apps">
        {shown.map(({ file, name, running }) => {
          const on = !without.includes(file);
          return (
            <li key={file} className="flex items-center gap-3 py-2">
              <AppWindow size={15} className={on ? 'shrink-0 text-accent' : 'shrink-0 text-faint'} aria-hidden />
              <div className="min-w-0 flex-1">
                <p className="flex items-center gap-2">
                  <span className="truncate text-[12.5px] font-medium text-text">{name}</span>
                  <Badge tone={running ? 'good' : 'neutral'}>{running ? 'Running' : 'Closed'}</Badge>
                </p>
                <p className="truncate text-[11px] text-muted">{file}</p>
              </div>
              {!running && on && <IconButton icon={X} label={`Remove ${name} from this list`} size={13} onClick={() => forget(file)} />}
              <Switch label={`Glass for ${name}`} checked={on} disabled={disabled} onChange={() => set('glassExcept', on ? [...without, file] : without.filter((other) => other !== file))} />
            </li>
          );
        })}
        {shown.length === 0 && !failed && <li className="py-3 text-[12px] text-muted">{words ? `Nothing matches “${query.trim()}”.` : 'No other app has been open yet.'}</li>}
      </List>
    </div>
  );
}
