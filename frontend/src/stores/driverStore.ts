import { create } from 'zustand';
import { invoke } from '../lib/bridge';
import { messageOf } from '../lib/errors';
import { notify } from './notificationStore';
import type { DeviceDriver, InstallOutcome, MakerUpdate, ScanReport } from '../types/drivers';

type Phase = 'idle' | 'scanning' | 'installing';

interface DriverState {
  report: ScanReport | null;
  /** Instant device list (no online check), shown before the first scan. */
  inventory: DeviceDriver[] | null;
  loaded: boolean;
  phase: Phase;
  error: string | null;
  loadLast: () => Promise<void>;
  loadInventory: () => Promise<void>;
  scan: () => Promise<void>;
  install: (updateIds: string[], restorePoint: boolean) => Promise<InstallOutcome | null>;
  setIgnored: (updateId: string, ignore: boolean) => Promise<void>;
}

/** Driver Updater scan state, shared by the Scan page and the sidebar card. */
export const useDriverStore = create<DriverState>((set, get) => ({
  report: null,
  inventory: null,
  loaded: false,
  phase: 'idle',
  error: null,
  loadLast: async () => {
    if (get().loaded) return;
    try {
      const report = await invoke<ScanReport | null>('drivers_last_scan');
      set({ report, loaded: true });
    } catch {
      set({ loaded: true });
    }
  },
  loadInventory: async () => {
    try {
      set({ inventory: await invoke<DeviceDriver[]>('drivers_inventory') });
    } catch (error) {
      set({ error: messageOf(error) });
    }
  },
  scan: async () => {
    if (get().phase !== 'idle') return;
    set({ phase: 'scanning', error: null });
    try {
      set({ report: await invoke<ScanReport>('drivers_scan'), loaded: true });
    } catch (error) {
      set({ error: messageOf(error) });
    } finally {
      set({ phase: 'idle' });
    }
  },
  install: async (updateIds, restorePoint) => {
    set({ phase: 'installing', error: null });
    try {
      const outcome = await invoke<InstallOutcome>('drivers_install', { updateIds, restorePoint });
      const report = await invoke<ScanReport | null>('drivers_last_scan');
      set({ report });
      return outcome;
    } catch (error) {
      set({ error: messageOf(error) });
      return null;
    } finally {
      set({ phase: 'idle' });
    }
  },
  setIgnored: async (updateId, ignore) => {
    try {
      set({ report: await invoke<ScanReport | null>('drivers_set_ignored', { updateId, ignore }) });
    } catch (error) {
      notify('high', ignore ? 'Could not ignore the update' : 'Could not show the update again', messageOf(error));
    }
  },
}));

/** Newer drivers on the makers' own pages, without the hidden ones. */
export function makerUpdates(report: ScanReport | null): MakerUpdate[] {
  return (report?.makerUpdates ?? []).filter((update) => !update.ignored);
}

/** Updates that can be installed from here (matched + unmatched, ignoring hidden ones). */
export function updateCount(report: ScanReport | null): number {
  if (!report) return 0;
  return report.items.filter((item) => item.status === 'outdated').length + report.unmatchedOffers.length;
}

export function issueCount(report: ScanReport | null): number {
  if (!report) return 0;
  return updateCount(report) + makerUpdates(report).length + report.items.filter((item) => item.status === 'missing' || item.status === 'problem').length;
}
