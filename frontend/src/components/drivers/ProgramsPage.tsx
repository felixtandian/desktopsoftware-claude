import { CheckCircle2, Download, EyeOff, Eye, PackageCheck, RefreshCw, Search } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { formatRelative } from '../../lib/time';
import { programUpdates, useProgramStore } from '../../stores/programStore';
import type { Program } from '../../types/drivers';
import { Button, IconButton } from '../ui/Button';
import { ConfirmDialog } from '../ui/ConfirmDialog';
import { Badge, EmptyState, Skeleton } from '../ui/Display';
import { GlassCard } from '../ui/GlassCard';
import { SegmentedControl } from '../ui/SegmentedControl';
import { GearCard } from './GearCard';
import { useJobProgress } from './hooks';
import { Versions } from './MakerUpdates';
import { shownPrograms } from './programs';
import type { ProgramFilter } from './programs';

const FILTERS: { value: ProgramFilter; label: string }[] = [
  { value: 'updates', label: 'Updates' },
  { value: 'all', label: 'All programs' },
  { value: 'ignored', label: 'Ignored' },
];

function Row({ program, busy, canUpdate, onUpdate, onIgnore }: { program: Program; busy: string[] | null; canUpdate: boolean; onUpdate: () => void; onIgnore: () => void }) {
  const update = program.outdated && !program.ignored;
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 rounded-[var(--r-md)] px-3.5 py-2.5" style={{ background: 'var(--surface-sunken)' }}>
      <div className="min-w-[200px] flex-1">
        <p className="truncate text-[13px] font-semibold text-text" title={program.id}>{program.name}</p>
        <p className="truncate text-[11.5px] text-muted">{program.publisher || program.id}</p>
      </div>
      <Versions from={program.installed} to={program.outdated ? program.latest : null} />
      {update ? (
        <span className="flex items-center gap-1.5">
          <Button size="sm" variant="primary" icon={Download} loading={busy?.includes(program.id) ?? false} disabled={!canUpdate || busy !== null} onClick={onUpdate}>
            Update
          </Button>
          <IconButton icon={EyeOff} size={14} label={`Ignore updates of ${program.name}`} onClick={onIgnore} />
        </span>
      ) : program.ignored ? (
        <Button size="sm" variant="ghost" icon={Eye} onClick={onIgnore}>
          Stop ignoring
        </Button>
      ) : (
        <Badge tone={program.installed ? 'good' : 'neutral'}>{program.installed ? 'Up to date' : 'Can’t compare'}</Badge>
      )}
    </li>
  );
}

type PendingUpdate = {
  id: string;
  name: string;
  installed: string | null;
  latest: string | null;
};

/** Driver Booster: every installed program against the newest versions, and the software of the devices. */
export function ProgramsPage() {
  const { report, phase, updating, error, load, check, update, setIgnored } = useProgramStore();
  const progress = useJobProgress(['programCheck', 'programUpdate']);
  const [filter, setFilter] = useState<ProgramFilter>('updates');
  const [search, setSearch] = useState('');
  const [confirm, setConfirm] = useState<PendingUpdate[] | null>(null);

  useEffect(() => void load(), [load]);

  const updates = useMemo(() => programUpdates(report), [report]);
  const visible = useMemo(() => shownPrograms(report?.programs ?? [], filter, search), [report, filter, search]);
  const checking = phase === 'checking';
  const canUpdate = report?.wingetAvailable ?? false;

  let headline = 'Which of your programs are out of date?';
  if (checking) headline = 'Checking your programs…';
  else if (phase === 'updating') headline = 'Updating…';
  else if (report && report.tracked > 0) headline = updates.length === 0 ? 'Your programs are up to date.' : `${updates.length} program${updates.length === 1 ? ' has' : 's have'} an update.`;
  else if (report) headline = 'The list of versions could not be read.';

  let text = 'Compares what is installed with a list of more than 17,000 programs that Microsoft keeps for winget. The comparison happens on this PC.';
  if (progress) text = progress.message;
  else if (report && report.tracked > 0) text = `Checked ${formatRelative(report.checkedAtMs)} against ${report.tracked.toLocaleString('en')} programs. ${report.unknown > 0 ? `${report.unknown} of yours are not on the list.` : ''}`;

  return (
    <div className="flex flex-col gap-4">
      <GlassCard liquid>
        <div className="flex flex-wrap items-center gap-x-6 gap-y-4">
          <span className="grid h-14 w-14 shrink-0 place-items-center rounded-[18px] text-accent" style={{ background: 'rgb(var(--accent-rgb) / 0.12)' }}>
            <PackageCheck size={26} aria-hidden />
          </span>
          <div className="min-w-[240px] flex-1">
            <h2 className="text-[20px] font-semibold tracking-tight text-text">{headline}</h2>
            <p className="mt-1 text-[12.5px] text-muted" aria-live="polite">{text}</p>
          </div>
          <div className="flex gap-2">
            <Button variant={report && updates.length > 0 ? 'secondary' : 'primary'} icon={RefreshCw} loading={checking} disabled={phase !== 'idle'} onClick={() => void check()}>
              {report ? 'Check again' : 'Check now'}
            </Button>
            {updates.length > 1 && (
              <Button variant="primary" icon={Download} loading={phase === 'updating'} disabled={!canUpdate || phase !== 'idle'} onClick={() => setConfirm(updates)}>
                Update all
              </Button>
            )}
          </div>
        </div>
      </GlassCard>

      {(error || report?.error) && (
        <p role="alert" className="rounded-[var(--r-md)] px-4 py-3 text-[12.5px] text-bad" style={{ background: 'rgb(var(--bad-rgb) / 0.08)' }}>
          {error ?? `The newest list could not be downloaded: ${report?.error} ${report && report.tracked > 0 ? 'An older one was used.' : ''}`}
        </p>
      )}
      {report && !canUpdate && (
        <p className="rounded-[var(--r-md)] px-4 py-3 text-[12.5px] text-muted" style={{ background: 'rgb(var(--warn-rgb) / 0.08)' }}>
          winget (App Installer) is not available, so programs can’t be updated from here. Install <span className="font-semibold text-text">App Installer</span> from the Microsoft Store, then check again.
        </p>
      )}

      {checking && !report && (
        <GlassCard>
          <div className="flex flex-col gap-2">
            {Array.from({ length: 6 }, (_, index) => (
              <Skeleton key={index} className="h-14 w-full" />
            ))}
          </div>
        </GlassCard>
      )}

      {report && (
        <GearCard
          gear={report.gear}
          unnamed={report.unnamedGear}
          busy={updating}
          onUpdate={(id) => {
            const match = report.gear.find((item) => item.wingetId === id);
            setConfirm([
              {
                id,
                name: match?.program ?? match?.maker ?? id,
                installed: match?.installed ?? null,
                latest: match?.latest ?? null,
              },
            ]);
          }}
        />
      )}

      {report && report.programs.length > 0 && (
        <GlassCard title="Programs" subtitle="Updates are installed by winget from the maker’s own download.">
          <div className="mb-3 flex flex-wrap items-center gap-2.5">
            <SegmentedControl options={FILTERS} value={filter} onChange={setFilter} label="Show programs" size="sm" />
            <label className="ml-auto flex h-8 min-w-[200px] items-center gap-2 rounded-full border border-border px-3 focus-within:border-[var(--accent)]">
              <Search size={13} className="text-faint" aria-hidden />
              <input value={search} onChange={(event) => setSearch(event.target.value)} aria-label="Search programs" placeholder="Search programs" className="w-full bg-transparent text-[12.5px] text-text outline-none placeholder:text-faint" />
            </label>
          </div>
          {visible.length === 0 ? (
            <EmptyState
              icon={CheckCircle2}
              title={search ? 'No program found' : filter === 'ignored' ? 'Nothing is ignored' : 'Everything is up to date'}
              description={search ? 'Try another word.' : filter === 'ignored' ? 'Updates you hide are listed here.' : 'Every program on the list has its newest version.'}
            />
          ) : (
            <ul className="flex flex-col gap-1.5">
              {visible.map((program) => (
                <Row key={program.id} program={program} busy={updating} canUpdate={canUpdate} onUpdate={() => setConfirm([program])} onIgnore={() => void setIgnored(program.id, !program.ignored)} />
              ))}
            </ul>
          )}
        </GlassCard>
      )}

      <ConfirmDialog
        open={confirm !== null}
        title={confirm?.length === 1 ? `Update ${confirm[0]?.name}?` : `Update ${confirm?.length ?? 0} programs?`}
        body={
          <div className="flex flex-col gap-2">
            <p>winget downloads each installer from its maker and runs it, accepting its license terms. Close the programs first. Some installers show a Windows permission prompt.</p>
            <ul className="max-h-40 overflow-auto text-[12px]">
              {confirm?.map((program) => (
                <li key={program.id} className="truncate">
                  • {program.name}
                  {program.installed || program.latest ? `: ${program.installed ?? 'unknown'} → ${program.latest ?? 'latest'}` : ''}
                </li>
              ))}
            </ul>
          </div>
        }
        confirmLabel="Update"
        onCancel={() => setConfirm(null)}
        onConfirm={() => {
          const ids = confirm?.map((program) => program.id) ?? [];
          setConfirm(null);
          void update(ids);
        }}
      />
    </div>
  );
}
